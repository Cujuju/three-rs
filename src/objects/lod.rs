//! Port of `three.js/src/objects/LOD.js`.

use crate::cameras::RenderCamera;
use crate::core::{Object3D, ObjectRef, Raycaster};
use crate::math::Vector3;
use crate::objects::Payload;

/// One entry of `lod.levels`.
#[derive(Clone, Debug)]
pub struct LodLevel {
    /// The object shown at this level; a child of the LOD.
    pub object: ObjectRef,
    /// The distance from the camera at which this level takes over.
    pub distance: f64,
    /// The fraction of `distance` by which a visible level's threshold moves
    /// closer, so an object on the boundary does not flicker.
    pub hysteresis: f64,
}

impl LodLevel {
    /// The distance this level takes over at, hysteresis included.
    fn threshold(&self) -> f64 {
        if self.object.borrow().visible {
            self.distance - self.distance * self.hysteresis
        } else {
            self.distance
        }
    }
}

/// `LOD` — a node that shows one of several child objects, picked by the
/// distance to the camera.
///
/// The node is an `Object3D` with `type = 'LOD'`; this state is its
/// [`Payload::Lod`]. The methods that touch the tree take that node, because
/// the levels are its children. The renderer calls [`update`](Self::update)
/// for every camera it projects the scene with, shadow cameras included,
/// while [`auto_update`](Self::auto_update) is on.
#[derive(Debug)]
pub struct Lod {
    levels: Vec<LodLevel>,
    current_level: usize,
    /// `lod.autoUpdate` — whether the renderer picks the level each render.
    pub auto_update: bool,
}

impl Default for Lod {
    fn default() -> Self {
        Self {
            levels: Vec::new(),
            current_level: 0,
            auto_update: true,
        }
    }
}

/// Has no levels: they are children, and a cloned [`Object3D`] has none.
/// [`Lod::clone_node`] is three's `lod.clone()`.
impl Clone for Lod {
    fn clone(&self) -> Self {
        Self {
            auto_update: self.auto_update,
            ..Self::default()
        }
    }
}

impl Lod {
    /// `new LOD()`, as a scene-graph [`ObjectRef`], with no levels.
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`.
    pub fn new() -> ObjectRef {
        Object3D {
            object_type: "LOD",
            payload: Payload::Lod(Self::default()),
            ..Default::default()
        }
        .into_node()
    }

    /// `lod.levels`, nearest first.
    pub fn levels(&self) -> &[LodLevel] {
        &self.levels
    }

    /// `LOD.getCurrentLevel()` — the index [`update`](Self::update) last
    /// picked.
    pub fn current_level(&self) -> usize {
        self.current_level
    }

    /// `LOD.addLevel( object, distance, hysteresis )` — three defaults both
    /// numbers to 0. The sign of `distance` is dropped, and a level goes
    /// after any other at the same distance.
    ///
    /// # Panics
    ///
    /// If `lod` is not a `Lod` node, as every associated function here does.
    pub fn add_level(lod: &ObjectRef, object: &ObjectRef, distance: f64, hysteresis: f64) {
        let distance = distance.abs();
        with_state_mut(lod, |state| {
            let index = state
                .levels
                .iter()
                .position(|level| distance < level.distance)
                .unwrap_or(state.levels.len());
            state.levels.insert(
                index,
                LodLevel {
                    object: object.clone(),
                    distance,
                    hysteresis,
                },
            );
        });
        lod.add(object);
    }

    /// `LOD.removeLevel( distance )` — removes the first level at exactly
    /// `distance`, and its object from the node. Whether there was one.
    pub fn remove_level(lod: &ObjectRef, distance: f64) -> bool {
        let removed = with_state_mut(lod, |state| {
            let index = state
                .levels
                .iter()
                .position(|level| level.distance == distance)?;
            Some(state.levels.remove(index))
        });
        if let Some(level) = &removed {
            lod.remove(&level.object);
        }
        removed.is_some()
    }

    /// `LOD.getObjectForDistance( distance )` — `None` without levels.
    pub fn object_for_distance(&self, distance: f64) -> Option<ObjectRef> {
        self.level_for_distance(distance)
            .map(|index| self.levels[index].object.clone())
    }

    /// The last level whose threshold, and every one before it, `distance`
    /// has reached. Level 0 has no threshold.
    fn level_for_distance(&self, distance: f64) -> Option<usize> {
        let beyond_first = self.levels.get(1..).unwrap_or_default();
        let reached = beyond_first
            .iter()
            .take_while(|level| distance >= level.threshold())
            .count();
        (!self.levels.is_empty()).then_some(reached)
    }

    /// `LOD.update( camera )` — shows the level for the distance between the
    /// camera and the node, divided by the camera's zoom, and hides the
    /// others. Both world matrices must be up to date.
    pub fn update(lod: &ObjectRef, camera: &dyn RenderCamera) {
        let mut camera_position = Vector3::ZERO;
        camera_position.set_from_matrix_position(&camera.matrix_world());
        Self::update_from(lod, &camera_position, camera.zoom());
    }

    /// [`update`](Self::update) for a camera given by what it reads.
    pub(crate) fn update_from(lod: &ObjectRef, camera_position: &Vector3, zoom: f64) {
        let mut position = Vector3::ZERO;
        position.set_from_matrix_position(&lod.borrow().matrix_world);
        let distance = camera_position.distance_to(&position) / zoom;

        with_state_mut(lod, |state| {
            if state.levels.len() <= 1 {
                return;
            }
            // three shows level 0 before it walks the others.
            state.levels[0].object.borrow_mut().visible = true;
            let current = state
                .levels
                .iter()
                .skip(1)
                .take_while(|level| distance >= level.threshold())
                .count();
            for (index, level) in state.levels.iter().enumerate() {
                level.object.borrow_mut().visible = index == current;
            }
            state.current_level = current;
        });
    }

    /// `LOD.raycast( raycaster, intersects )`'s choice: the level the ray's
    /// origin is at the distance of.
    pub(crate) fn raycast_level(lod: &ObjectRef, raycaster: &Raycaster) -> Option<ObjectRef> {
        let object = lod.borrow();
        let mut position = Vector3::ZERO;
        position.set_from_matrix_position(&object.matrix_world);
        let distance = raycaster.ray.origin.distance_to(&position);
        object.payload.lod()?.object_for_distance(distance)
    }

    /// `lod.copy( source )` — `source`'s transform and other `Object3D` state,
    /// then a recursive clone of each of its levels added to `lod`'s own.
    /// Children of `source` that are not levels are not copied, as in three.
    pub fn copy(lod: &ObjectRef, source: &ObjectRef) {
        let mut copied = source.borrow().clone();
        let (levels, auto_update) =
            with_state(source, |state| (state.levels.clone(), state.auto_update));
        {
            let mut object = lod.borrow_mut();
            copied.id = object.id;
            copied.parent = object.parent.take();
            copied.children = std::mem::take(&mut object.children);
            copied.listeners = std::mem::take(&mut object.listeners);
            copied.on_before_render = object.on_before_render.take();
            copied.on_after_render = object.on_after_render.take();
            copied.payload = std::mem::take(&mut object.payload);
            *object = copied;
        }
        for level in &levels {
            Self::add_level(
                lod,
                &clone_recursive(&level.object),
                level.distance,
                level.hysteresis,
            );
        }
        with_state_mut(lod, |state| state.auto_update = auto_update);
    }

    /// `lod.clone()` — a new LOD with its own recursive clones of the levels.
    pub fn clone_node(lod: &ObjectRef) -> ObjectRef {
        let clone = Self::new();
        Self::copy(&clone, lod);
        clone
    }
}

/// `object.clone()` with its default `recursive = true`; a nested LOD clones
/// its levels through its own `copy()`.
fn clone_recursive(object: &ObjectRef) -> ObjectRef {
    if object.borrow().payload.is_lod() {
        return Lod::clone_node(object);
    }
    let clone = object.borrow().clone().into_node();
    for child in object.children() {
        clone.add(&clone_recursive(&child));
    }
    clone
}

fn with_state<R>(lod: &ObjectRef, read: impl FnOnce(&Lod) -> R) -> R {
    read(
        lod.borrow()
            .payload
            .lod()
            .expect("three-rs: Lod functions need a node made by Lod::new()"),
    )
}

fn with_state_mut<R>(lod: &ObjectRef, write: impl FnOnce(&mut Lod) -> R) -> R {
    write(
        lod.borrow_mut()
            .payload
            .lod_mut()
            .expect("three-rs: Lod functions need a node made by Lod::new()"),
    )
}
