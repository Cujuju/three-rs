//! Port of `three.js/src/objects/LOD.js`.

use crate::cameras::RenderCamera;
use crate::core::object_ref::ObjectRef;
use crate::core::{Intersection, Object3D, Raycaster};
use crate::math::{Matrix4, Vector3};
use crate::objects::Payload;

/// One entry of `LOD.levels`: `{ distance, hysteresis, object }`.
#[derive(Clone, Debug)]
pub struct LodLevel {
    /// The object drawn at this level, a child of the `LOD`.
    pub object: ObjectRef,
    /// The distance from the camera at which this level takes over.
    pub distance: f64,
    /// A fraction of `distance`: how much nearer the camera has to come before
    /// a visible level is given up again, which avoids flickering at the
    /// boundary. With [`Lod::transition`], the band before `distance` over
    /// which the level fades in.
    pub hysteresis: f64,
}

/// `LOD` — Level of Detail: shows one of its levels depending on how far the
/// camera is, so a distant object costs less to draw.
///
/// The node is an `Object3D` with `type = 'LOD'`; this state is its
/// [`Payload::Lod`]. The levels are ordinary children, so the operations that
/// touch the tree take the node:
///
/// ```
/// use three_rs::{Lod, Object3D};
///
/// let lod = Lod::new();
/// Lod::add_level(&lod, &Object3D::default().into_node(), 0.0, 0.0);
/// Lod::add_level(&lod, &Object3D::default().into_node(), 30.0, 0.1);
/// lod.borrow_mut().payload.lod_mut().unwrap().transition = true;
/// ```
///
/// The renderer calls [`Lod::update`] while it walks the scene for a view, not
/// for a shadow map, unless [`auto_update`](Self::auto_update) is off.
#[derive(Clone, Debug)]
pub struct Lod {
    /// `LOD.levels`, ordered by distance. Add with [`Lod::add_level`], which
    /// also makes the object a child.
    pub(crate) levels: Vec<LodLevel>,
    /// `LOD._currentLevel`.
    current_level: usize,
    /// `LOD._transitionProgress`.
    transition_progress: f64,
    /// `LOD.autoUpdate` — whether the renderer updates the levels itself. With
    /// it off, call [`Lod::update`] in the render loop.
    pub auto_update: bool,
    /// `LOD.transition` — whether adjacent levels crossfade over the
    /// hysteresis band instead of switching at once. Both levels are visible
    /// in the band; their materials blend them with
    /// [`lod_transition`](crate::nodes::tsl::lod_transition) or
    /// [`lod_dither`](crate::nodes::tsl::lod_dither).
    pub transition: bool,
}

impl Default for Lod {
    fn default() -> Self {
        Self {
            levels: Vec::new(),
            current_level: 0,
            transition_progress: 0.0,
            auto_update: true,
            transition: false,
        }
    }
}

impl Lod {
    /// `new LOD()`, as a scene-graph [`ObjectRef`], with no levels.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`, as `ClippingGroup::new` does.
    pub fn new() -> ObjectRef {
        let mut object = Object3D {
            object_type: "LOD",
            ..Default::default()
        };
        object.payload = Payload::Lod(Box::default());
        object.into_node()
    }

    /// `LOD.levels`, ordered by distance.
    pub fn levels(&self) -> &[LodLevel] {
        &self.levels
    }

    /// `lod.levels[ i ].distance = …`: the levels in place, to change their
    /// distances and hystereses. Keep the distances in order.
    pub fn levels_mut(&mut self) -> &mut [LodLevel] {
        &mut self.levels
    }

    /// `lod.getCurrentLevel()` — the index of the level [`Lod::update`] chose.
    pub fn current_level(&self) -> usize {
        self.current_level
    }

    /// `lod.getTransitionProgress()` — how far the crossfade from the current
    /// level to the next one is, 0 when the current level is drawn alone.
    pub fn transition_progress(&self) -> f64 {
        self.transition_progress
    }

    /// `lod.clone()` / `new LOD().copy( lod )`: a new `LOD` whose levels are
    /// `level.object.clone()`, the whole subtree of each.
    ///
    /// # Panics
    /// If `source` is not a `LOD`.
    pub fn copy(source: &ObjectRef) -> ObjectRef {
        // `super.copy( source, false )`.
        let mut object = source.borrow().clone();
        let state = object.payload.lod().expect(NOT_A_LOD).clone();
        object.payload = Payload::Lod(Box::new(Self {
            auto_update: state.auto_update,
            transition: state.transition,
            ..Self::default()
        }));
        let lod = object.into_node();
        for level in &state.levels {
            Self::add_level(
                &lod,
                &clone_tree(&level.object),
                level.distance,
                level.hysteresis,
            );
        }
        lod
    }

    /// `lod.addLevel( object, distance, hysteresis )`: show `object` from
    /// `distance` on, and add it as a child. Three's defaults for the last two
    /// are 0.
    ///
    /// # Panics
    /// If `lod` is not a `LOD`.
    pub fn add_level(lod: &ObjectRef, object: &ObjectRef, distance: f64, hysteresis: f64) {
        let distance = distance.abs();
        {
            let mut node = lod.borrow_mut();
            let levels = &mut node.payload.lod_mut().expect(NOT_A_LOD).levels;
            let at = levels
                .iter()
                .position(|level| distance < level.distance)
                .unwrap_or(levels.len());
            levels.insert(
                at,
                LodLevel {
                    object: object.clone(),
                    distance,
                    hysteresis,
                },
            );
        }
        lod.add(object);
    }

    /// `lod.removeLevel( distance )`: drop the level at exactly `distance`,
    /// and its object from the tree. Whether there was one.
    ///
    /// # Panics
    /// If `lod` is not a `LOD`.
    pub fn remove_level(lod: &ObjectRef, distance: f64) -> bool {
        let removed = {
            let mut node = lod.borrow_mut();
            let levels = &mut node.payload.lod_mut().expect(NOT_A_LOD).levels;
            levels
                .iter()
                .position(|level| level.distance == distance)
                .map(|at| levels.remove(at))
        };
        match removed {
            Some(level) => {
                lod.remove(&level.object);
                true
            }
            None => false,
        }
    }

    /// The distance `level` takes over at: nearer by its hysteresis while it
    /// is shown, unless the band is a crossfade.
    fn level_distance(&self, level: &LodLevel) -> f64 {
        if level.object.borrow().visible && !self.transition {
            level.distance - level.distance * level.hysteresis
        } else {
            level.distance
        }
    }

    /// `lod.getObjectForDistance( distance )` — the object of the last level
    /// at or before `distance`, the first level's if there is none, and `None`
    /// without levels.
    pub fn object_for_distance(&self, distance: f64) -> Option<ObjectRef> {
        let i = (1..self.levels.len())
            .find(|&i| distance < self.level_distance(&self.levels[i]))
            .unwrap_or(self.levels.len());
        self.levels
            .get(i.saturating_sub(1))
            .map(|l| l.object.clone())
    }

    /// `lod.update( camera )`: show the level for the camera's distance and
    /// hide the others. Reads both world matrices as they are.
    ///
    /// # Panics
    /// If `lod` is not a `LOD`.
    pub fn update(lod: &ObjectRef, camera: &dyn RenderCamera) {
        Self::update_for(lod, &position(&camera.matrix_world()), camera.zoom());
    }

    /// [`Lod::update`] for a camera reduced to what it reads.
    pub(crate) fn update_for(lod: &ObjectRef, camera_position: &Vector3, zoom: f64) {
        let mut node = lod.borrow_mut();
        let distance = camera_position.distance_to(&position(&node.matrix_world)) / zoom;
        let state = node.payload.lod_mut().expect(NOT_A_LOD);
        let count = state.levels.len();
        if count <= 1 {
            return;
        }
        let show = |i: usize, visible: bool| state.levels[i].object.borrow_mut().visible = visible;

        show(0, true);
        let mut i = 1;
        while i < count {
            if distance < state.level_distance(&state.levels[i]) {
                break;
            }
            show(i - 1, false);
            show(i, true);
            i += 1;
        }

        let current_level = i - 1;
        let mut transition_progress = 0.0;

        // With transitions, the next level fades in over its hysteresis band,
        // before its distance.
        if state.transition && i < count && state.levels[i].hysteresis > 0.0 {
            let end = state.levels[i].distance;
            let start = end * (1.0 - state.levels[i].hysteresis.min(1.0));
            if distance > start {
                show(i, true);
                transition_progress = (distance - start) / (end - start);
                i += 1;
            }
        }

        for i in i..count {
            show(i, false);
        }

        state.current_level = current_level;
        state.transition_progress = transition_progress;
    }

    /// `lod.raycast( raycaster, intersects )`: the object of the level at the
    /// ray's distance. The raycaster then visits the children as it does any
    /// node's, so that level's hits are found twice, as they are in three.
    pub(crate) fn raycast(
        lod: &ObjectRef,
        raycaster: &Raycaster,
        intersects: &mut Vec<Intersection>,
    ) {
        let object = {
            let node = lod.borrow();
            let distance = raycaster
                .ray
                .origin
                .distance_to(&position(&node.matrix_world));
            node.payload
                .lod()
                .expect(NOT_A_LOD)
                .object_for_distance(distance)
        };
        if let Some(object) = object {
            object.raycast(raycaster, intersects);
        }
    }
}

const NOT_A_LOD: &str = "three-rs: the object is not a LOD";

/// `_v.setFromMatrixPosition( matrix )`.
fn position(matrix: &Matrix4) -> Vector3 {
    let mut position = Vector3::ZERO;
    position.set_from_matrix_position(matrix);
    position
}

/// `object.clone()`, which is recursive. A `LOD` inside a level is copied as
/// its own `copy()` does.
pub(crate) fn clone_tree(object: &ObjectRef) -> ObjectRef {
    if object.borrow().payload.lod().is_some() {
        return Lod::copy(object);
    }
    let copy = object.borrow().clone().into_node();
    for child in object.children() {
        copy.add(&clone_tree(&child));
    }
    copy
}

#[cfg(test)]
mod tests {
    //! `three.js/test/unit/src/objects/LOD.tests.js`, and what it leaves out.
    use super::*;
    use crate::cameras::PerspectiveCamera;

    fn object() -> ObjectRef {
        Object3D::default().into_node()
    }

    fn levels(lod: &ObjectRef) -> Vec<LodLevel> {
        lod.borrow().payload.lod().unwrap().levels().to_vec()
    }

    fn at(lod: &ObjectRef, distance: f64) -> Option<ObjectRef> {
        let node = lod.borrow();
        node.payload.lod().unwrap().object_for_distance(distance)
    }

    fn state(lod: &ObjectRef) -> (usize, f64) {
        let node = lod.borrow();
        let lod = node.payload.lod().unwrap();
        (lod.current_level(), lod.transition_progress())
    }

    #[test]
    fn defaults() {
        let lod = Lod::new();
        assert_eq!(lod.borrow().object_type, "LOD");
        assert!(levels(&lod).is_empty());
        assert!(lod.borrow().payload.lod().unwrap().auto_update);
        assert!(!lod.borrow().payload.lod().unwrap().transition);
    }

    #[test]
    fn copy_clones_the_levels() {
        let lod1 = Lod::new();
        let (high, mid, low) = (object(), object(), object());
        high.add(&object());
        Lod::add_level(&lod1, &high, 5.0, 0.0);
        Lod::add_level(&lod1, &mid, 25.0, 0.0);
        Lod::add_level(&lod1, &low, 50.0, 0.0);
        lod1.borrow_mut().payload.lod_mut().unwrap().auto_update = false;

        let lod2 = Lod::copy(&lod1);
        assert!(!lod2.borrow().payload.lod().unwrap().auto_update);
        let copied = levels(&lod2);
        assert_eq!(copied.len(), 3);
        assert!(!ObjectRef::ptr_eq(&copied[0].object, &high));
        assert_eq!(copied[0].object.children().len(), 1);
        assert_eq!(lod2.children().len(), 3);
        assert_eq!(lod1.children().len(), 3);
    }

    #[test]
    fn add_level_and_remove_level() {
        let lod = Lod::new();
        let (high, mid, low) = (object(), object(), object());
        // Out of order, and one negative distance.
        Lod::add_level(&lod, &low, -50.0, 0.10);
        Lod::add_level(&lod, &high, 5.0, 0.0);
        Lod::add_level(&lod, &mid, 25.0, 0.05);

        let found = levels(&lod);
        assert_eq!(found.len(), 3);
        for (level, (object, distance, hysteresis)) in
            found
                .iter()
                .zip([(&high, 5.0, 0.0), (&mid, 25.0, 0.05), (&low, 50.0, 0.10)])
        {
            assert!(ObjectRef::ptr_eq(&level.object, object));
            assert_eq!((level.distance, level.hysteresis), (distance, hysteresis));
        }

        assert!(!Lod::remove_level(&lod, 24.0));
        assert!(Lod::remove_level(&lod, 25.0));
        assert_eq!(levels(&lod).len(), 2);
        assert_eq!(lod.children().len(), 2);
        assert!(mid.parent().is_none());
    }

    #[test]
    fn get_object_for_distance() {
        let lod = Lod::new();
        let (high, mid, low) = (object(), object(), object());
        assert!(at(&lod, 5.0).is_none());

        Lod::add_level(&lod, &high, 5.0, 0.0);
        for distance in [0.0, 10.0] {
            assert!(ObjectRef::ptr_eq(&at(&lod, distance).unwrap(), &high));
        }

        Lod::add_level(&lod, &mid, 25.0, 0.0);
        Lod::add_level(&lod, &low, 50.0, 0.0);
        for (distance, object) in [
            (0.0, &high),
            (10.0, &high),
            (25.0, &mid),
            (50.0, &low),
            (60.0, &low),
        ] {
            assert!(ObjectRef::ptr_eq(&at(&lod, distance).unwrap(), object));
        }
    }

    fn update_at(lod: &ObjectRef, distance: f64, zoom: f64) {
        let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 2000.0);
        camera.zoom = zoom;
        camera.node.borrow_mut().position.set(0.0, 0.0, distance);
        RenderCamera::update_matrix_world(&mut camera);
        Lod::update(lod, &camera);
    }

    #[test]
    fn update_with_transition() {
        let lod = Lod::new();
        let (high, low) = (object(), object());
        lod.borrow_mut().payload.lod_mut().unwrap().transition = true;
        Lod::add_level(&lod, &high, 0.0, 0.0);
        Lod::add_level(&lod, &low, 50.0, 0.2); // fades in from 40 to 50
        let shown = || (high.borrow().visible, low.borrow().visible);

        update_at(&lod, 30.0, 1.0);
        assert_eq!((shown(), state(&lod)), ((true, false), (0, 0.0)));
        update_at(&lod, 45.0, 1.0);
        assert_eq!((shown(), state(&lod)), ((true, true), (0, 0.5)));
        update_at(&lod, 60.0, 1.0);
        assert_eq!((shown(), state(&lod)), ((false, true), (1, 0.0)));
        // `distance / camera.zoom`.
        update_at(&lod, 90.0, 2.0);
        assert_eq!((shown(), state(&lod)), ((true, true), (0, 0.5)));
    }

    /// Without transitions the hysteresis holds a visible level until the
    /// camera is nearer than the reduced distance.
    #[test]
    fn update_with_hysteresis() {
        let lod = Lod::new();
        let (high, low) = (object(), object());
        Lod::add_level(&lod, &high, 0.0, 0.0);
        Lod::add_level(&lod, &low, 50.0, 0.2);
        let shown = || (high.borrow().visible, low.borrow().visible);

        update_at(&lod, 30.0, 1.0);
        assert_eq!(shown(), (true, false));
        update_at(&lod, 45.0, 1.0);
        assert_eq!(shown(), (true, false));
        update_at(&lod, 50.0, 1.0);
        assert_eq!(shown(), (false, true));
        update_at(&lod, 45.0, 1.0);
        assert_eq!(shown(), (false, true));
        update_at(&lod, 39.0, 1.0);
        assert_eq!(shown(), (true, false));
    }

    #[test]
    fn raycast_without_levels() {
        let mut hits = Vec::new();
        Lod::new().raycast(&Raycaster::default(), &mut hits);
        assert!(hits.is_empty());
    }
}
