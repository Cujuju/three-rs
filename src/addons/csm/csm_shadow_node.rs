//! Port of `three.js/examples/jsm/csm/CSMShadowNode.js`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::cameras::RenderCamera;
use crate::core::{ObjectRef, WeakObjectRef};
use crate::lights::{
    DirectionalLight, LightShadow, ShadowBaseNode, ShadowCamera, ShadowReferences, ShadowSetup,
};
use crate::math::math_utils::lerp;
use crate::math::{Box3, Color, Matrix4, Quaternion, Vector2, Vector3};
use crate::nodes::node::{SettableValue, UniformGroup, UniformSource};
use crate::nodes::tsl::{
    float, if_then, position_view, to_var, uint, uniform, uniform_array_render, vec2, vec4,
    view_z_to_orthographic_depth, UniformArray,
};
use crate::nodes::{NodeRef, Type};

use super::CsmFrustum;

/// `customSplitsCallback( amount, near, far, target )`: returns what three's
/// pushes into `target`, the far end of each cascade as a fraction of `far`.
type CustomSplits = dyn Fn(usize, f64, f64) -> Vec<f64>;

/// `CSMShadowNode.mode`: how the camera's depth range is divided.
#[derive(Clone, Default)]
pub enum CsmMode {
    /// `'practical'`: halfway between the other two.
    #[default]
    Practical,
    /// `'uniform'`: cascades of equal depth.
    Uniform,
    /// `'logarithmic'`: each cascade deeper than the last by one ratio.
    Logarithmic,
    /// `'custom'`: three's `customSplitsCallback`.
    Custom(Rc<CustomSplits>),
}

/// The `data` argument of `new CSMShadowNode( light, data )`.
#[derive(Clone)]
pub struct CsmParameters {
    /// `data.cascades`: the number of shadow maps.
    pub cascades: usize,
    /// `data.maxFar`: shadows end here, or at the camera's far plane.
    pub max_far: f64,
    /// `data.mode`, with `data.customSplitsCallback` in it.
    pub mode: CsmMode,
    /// `data.lightMargin`: how far each cascade's light stands back from its
    /// slice of the frustum.
    pub light_margin: f64,
}

impl Default for CsmParameters {
    fn default() -> Self {
        Self {
            cascades: 3,
            max_far: 100_000.0,
            mode: CsmMode::Practical,
            light_margin: 200.0,
        }
    }
}

/// `CSMShadowNode.camera`, as it was in the last render or
/// [`CsmShadowNode::update_frustums`]. Three keeps the camera object; the
/// port's is the application's to own.
#[derive(Clone)]
struct CsmCamera {
    id: u32,
    near: f64,
    far: f64,
    projection_matrix: Matrix4,
    matrix_world: Matrix4,
    reversed_depth: bool,
    node: Option<ObjectRef>,
}

impl CsmCamera {
    fn of(camera: &dyn RenderCamera) -> Self {
        Self {
            id: camera.id(),
            near: camera.near(),
            far: camera.far(),
            projection_matrix: camera.projection_matrix(),
            matrix_world: camera.matrix_world(),
            reversed_depth: camera.reversed_depth(),
            node: camera.node().cloned(),
        }
    }
}

/// `new CSMShadowNode( light, data )` — cascaded shadow maps: a directional
/// light's shadow split over several maps, each fitted to one slice of the
/// camera's depth range, so the nearest slice gets as many texels as the
/// farthest.
///
/// ```no_run
/// # use three_rs::addons::csm::{CsmParameters, CsmShadowNode};
/// # use three_rs::{Color, DirectionalLight};
/// let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
/// light.borrow_mut().cast_shadow = true;
/// let csm = CsmShadowNode::new(&light, CsmParameters::default());
/// light
///     .borrow_mut()
///     .light_mut()
///     .and_then(|light| light.shadow.as_mut())
///     .unwrap()
///     .shadow_base_node = Some(csm);
/// ```
///
/// The cascades are fitted to the first camera that renders the light, or to
/// the one last given to [`update_frustums`](Self::update_frustums); the
/// light's own `shadow` is only the template they are cloned from, at that
/// first render.
///
/// # Divergences
///
/// - Three adds each cascade's `LwLight` to the light's parent, so the world
///   matrix composes there. The port's stand-ins are light objects, which in
///   the scene would shine; they stay out of it and take the parent's world
///   matrix by hand. There is so nothing for `dispose()` to remove.
/// - Three samples a camera object it holds. Here the camera's state is taken
///   when it renders, so a changed projection reaches the cascades through
///   [`update_frustums`](Self::update_frustums), as in three, but with the
///   camera passed in.
pub struct CsmShadowNode {
    light: WeakObjectRef,
    /// `this.cascades`.
    cascades: usize,
    /// `this.maxFar`. Call [`update_frustums`](Self::update_frustums) after
    /// changing it.
    pub max_far: Cell<f64>,
    /// `this.mode`. Call [`update_frustums`](Self::update_frustums) after
    /// changing it.
    pub mode: RefCell<CsmMode>,
    /// `this.lightMargin`.
    pub light_margin: Cell<f64>,
    /// `this.fade`: blends each cascade into the next. Call
    /// [`update_frustums`](Self::update_frustums) after changing it. Three has
    /// to rebuild the shadow for it to take effect; here the next render does.
    pub fade: Cell<bool>,
    state: RefCell<State>,

    // The nodes `setup()` makes, held so that every material reads the same
    // bindings.
    camera_near_value: SettableValue,
    camera_near: NodeRef,
    shadow_far_value: SettableValue,
    shadow_far: NodeRef,
    cascades_value: Rc<RefCell<Vec<Vector2>>>,
    cascades_node: UniformArray,
}

#[derive(Default)]
struct State {
    camera: Option<CsmCamera>,
    breaks: Vec<f64>,
    main_frustum: CsmFrustum,
    frustums: Vec<CsmFrustum>,
    lights: Vec<ObjectRef>,
}

impl CsmShadowNode {
    /// `new CSMShadowNode( light, data )`.
    ///
    /// # Panics
    ///
    /// If `parameters.cascades` is 0, which three reads as its default of 3.
    pub fn new(light: &ObjectRef, parameters: CsmParameters) -> Rc<Self> {
        let cascades = parameters.cascades;
        assert!(cascades > 0, "three-rs: a CsmShadowNode needs a cascade");

        // `reference( 'camera.near', 'float', this ).setGroup( renderGroup )`,
        // `uniform( 'float' ).setGroup( renderGroup ).setName( 'shadowFar' )`.
        let render_uniform = |name| {
            let value = SettableValue::new(vec![0.0]);
            let source = UniformSource::Settable(value.clone());
            let node = uniform(source, Type::F32, UniformGroup::Render, name);
            (value, node)
        };
        let (camera_near_value, camera_near) = render_uniform(None);
        let (shadow_far_value, shadow_far) = render_uniform(Some("shadowFar"));

        // `reference( '_cascades', 'vec2', this ).setGroup( renderGroup )
        // .setName( 'cascades' )`.
        let cascades_value = Rc::new(RefCell::new(vec![Vector2::default(); cascades]));
        let read = cascades_value.clone();
        let cascades_node = uniform_array_render("cascades", cascades, move || {
            read.borrow()
                .iter()
                .flat_map(|v| [v.x, v.y, 0.0, 0.0])
                .collect()
        });

        Rc::new(Self {
            light: light.downgrade(),
            cascades,
            max_far: Cell::new(parameters.max_far),
            mode: RefCell::new(parameters.mode),
            light_margin: Cell::new(parameters.light_margin),
            fade: Cell::new(false),
            state: RefCell::default(),
            camera_near_value,
            camera_near,
            shadow_far_value,
            shadow_far,
            cascades_value,
            cascades_node,
        })
    }

    /// `this.cascades`.
    pub fn cascades(&self) -> usize {
        self.cascades
    }

    /// `this.breaks`: each cascade's far end as a fraction of the shadowed
    /// range. Empty before the first render.
    pub fn breaks(&self) -> Vec<f64> {
        self.state.borrow().breaks.clone()
    }

    /// `this.mainFrustum`, in view space: the camera's frustum up to
    /// `max_far`. `None` before the first render.
    pub fn main_frustum(&self) -> Option<CsmFrustum> {
        let state = self.state.borrow();
        state.camera.as_ref().map(|_| state.main_frustum)
    }

    /// `this.frustums`, in view space: one per cascade. Empty before the first
    /// render.
    pub fn frustums(&self) -> Vec<CsmFrustum> {
        self.state.borrow().frustums.clone()
    }

    /// `this.lights`: the lights the cascades are rendered from. Their
    /// `shadow`s can be changed, as `csm.lights[ i ].shadow` can. Empty before
    /// the first render.
    pub fn lights(&self) -> Vec<ObjectRef> {
        self.state.borrow().lights.clone()
    }

    /// The position, rotation and scale of `this.camera`; `None` before the
    /// first render.
    pub(super) fn camera_pose(&self) -> Option<(Vector3, Quaternion, Vector3)> {
        let state = self.state.borrow();
        let camera = state.camera.as_ref()?;
        if let Some(node) = &camera.node {
            let object = node.borrow();
            return Some((object.position, object.quaternion, object.scale));
        }
        let (mut position, mut quaternion, mut scale) = (
            Vector3::default(),
            Quaternion::default(),
            Vector3::default(),
        );
        camera
            .matrix_world
            .decompose(&mut position, &mut quaternion, &mut scale);
        Some((position, quaternion, scale))
    }

    /// `csm.camera = camera; csm.updateFrustums()`: refits the cascades to
    /// `camera`. Call it when the camera's projection, `max_far`, `mode` or
    /// `fade` changes. Does nothing before the first render, which does it.
    pub fn update_frustums(&self, camera: &dyn RenderCamera) {
        if self.state.borrow().camera.is_none() {
            return;
        }
        self.fit(camera);
    }

    fn fit(&self, camera: &dyn RenderCamera) {
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let camera = CsmCamera::of(camera);
        let far = camera.far.min(self.max_far.get());

        // `_getBreaks()`
        state.breaks = breaks(&self.mode.borrow(), self.cascades, camera.near, far);

        // `_initCascades()`
        state.main_frustum.reversed_depth = camera.reversed_depth;
        state
            .main_frustum
            .set_from_projection_matrix(&camera.projection_matrix, self.max_far.get());
        state.frustums = state.main_frustum.split(&state.breaks);

        // `_updateShadowBounds()`
        for (frustum, light) in state.frustums.iter().zip(&state.lights) {
            // Get the two points that represent that furthest points on the
            // frustum assuming that's either the diagonal across the far plane
            // or the diagonal across the whole frustum itself.
            let near_verts = &frustum.vertices.near;
            let far_verts = &frustum.vertices.far;
            let point1 = far_verts[0];
            let mut squared_bb_width = point1
                .distance_to(&far_verts[2])
                .max(point1.distance_to(&near_verts[2]));
            if self.fade.get() {
                // expand the shadow extents by the fade margin if fade is
                // enabled.
                let linear_depth = far_verts[0].z / (far - camera.near);
                squared_bb_width += 0.25 * linear_depth.powi(2) * (far - camera.near);
            }

            let half = squared_bb_width / 2.0;
            with_shadow(light, |shadow| {
                shadow.camera.set_bounds(-half, half, half, -half);
                shadow.camera.update_projection_matrix();
            });
        }

        // `_setLightBreaks()`
        let mut previous = 0.0;
        for (cascade, amount) in self
            .cascades_value
            .borrow_mut()
            .iter_mut()
            .zip(&state.breaks)
        {
            *cascade = Vector2::new(previous, *amount);
            previous = *amount;
        }

        state.camera = Some(camera);
    }

    /// `_init( builder )`: a light per cascade, with the owning light's shadow
    /// cloned and its bias grown by the cascade's number.
    fn init(&self, light: &ObjectRef, camera: &dyn RenderCamera) {
        let template = with_shadow(light, |shadow| shadow.clone());
        self.state.borrow_mut().lights = (0..self.cascades)
            .map(|i| {
                let mut shadow = template.clone();
                shadow.bias *= (i + 1) as f64;
                shadow.shadow_node = None;

                let light = DirectionalLight::new(Color::default(), 0.0);
                let mut object = light.borrow_mut();
                object.cast_shadow = true;
                if let Some(light) = object.light_mut() {
                    light.shadow = Some(Box::new(shadow));
                }
                drop(object);
                light
            })
            .collect();
        self.fit(camera);
    }

    /// `viewZToOrthographicDepth( positionView.z, cameraNear, shadowFar )
    /// .toVar( 'linearDepth' )`: what each cascade's range is compared with.
    fn linear_depth(&self) -> NodeRef {
        to_var(
            Some("linearDepth"),
            view_z_to_orthographic_depth(
                position_view().z(),
                self.camera_near.clone(),
                self.shadow_far.clone(),
            ),
        )
    }

    /// `_setupFade()`.
    fn setup_fade(&self, shadows: Vec<ShadowSetup>, out: &mut Vec<NodeRef>) -> NodeRef {
        let linear_depth = self.linear_depth();
        let last_cascade = self.cascades - 1;

        let ret = to_var(Some("shadowValue"), vec4(1.0, 1.0, 1.0, 1.0));
        let cascade = to_var(Some("cascade"), vec2(0.0, 0.0));
        // `toVar()` puts its assignment where it is called, ahead of the
        // branches that first use the variable.
        out.push(ret.clone());
        let cascade_center = to_var(Some("cascadeCenter"), float(0.0));
        let margin = to_var(Some("margin"), float(0.0));
        let csm_x = to_var(Some("csmX"), float(0.0));
        let csm_y = to_var(Some("csmY"), float(0.0));
        out.extend([&cascade, &cascade_center, &margin, &csm_x, &csm_y].map(NodeRef::clone));

        for (i, shadow) in shadows.into_iter().enumerate() {
            out.push(cascade.assign(self.cascades_node.element_xy(uint(i as u32))));
            out.push(cascade_center.assign(cascade.x().add(cascade.y()).div(2.0)));

            let closest_edge = linear_depth
                .less_than(cascade_center.clone())
                .select(cascade.x(), cascade.y());
            out.push(margin.assign(float(0.25).mul(closest_edge.pow(2.0))));

            out.push(csm_x.assign(cascade.x().sub(margin.div(2.0))));
            out.push(csm_y.assign(if i == last_cascade {
                cascade.y()
            } else {
                cascade.y().add(margin.div(2.0))
            }));

            let in_range = linear_depth
                .greater_than_equal(csm_x.clone())
                .and(linear_depth.less_than_equal(csm_y.clone()));

            let dist = to_var(
                None,
                linear_depth
                    .sub(csm_x.clone())
                    .min(csm_y.sub(linear_depth.clone())),
            );
            let mut ratio = dist.div(margin.clone()).clamp(0.0, 1.0);
            if i == 0 {
                // don't fade at nearest edge
                ratio = linear_depth
                    .greater_than(cascade_center.clone())
                    .select(ratio, 1.0);
            }

            let mut body = vec![dist];
            body.extend(shadow.statements);
            body.push(ret.assign(ret.sub(shadow.node.one_minus().mul(ratio))));
            out.push(if_then(in_range, body));
        }

        ret
    }

    /// `_setupStandard()`.
    fn setup_standard(&self, shadows: Vec<ShadowSetup>, out: &mut Vec<NodeRef>) -> NodeRef {
        let linear_depth = self.linear_depth();

        let ret = to_var(Some("shadowValue"), vec4(1.0, 1.0, 1.0, 1.0));
        let cascade = to_var(Some("cascade"), vec2(0.0, 0.0));
        // `toVar()` puts its assignment where it is called, ahead of the
        // branches that first use the variable.
        out.push(ret.clone());

        for (i, shadow) in shadows.into_iter().enumerate() {
            out.push(cascade.assign(self.cascades_node.element_xy(uint(i as u32))));

            let in_range = linear_depth
                .greater_than_equal(cascade.x())
                .and(linear_depth.less_than_equal(cascade.y()));

            let mut body = shadow.statements;
            body.push(ret.assign(shadow.node.to(Type::Vec4)));
            out.push(if_then(in_range, body));
        }

        ret
    }
}

impl ShadowBaseNode for CsmShadowNode {
    fn update_before(&self, camera: &dyn RenderCamera) -> Vec<ObjectRef> {
        let Some(light) = self.light.upgrade() else {
            return Vec::new();
        };

        // `setup()`: `if ( this.camera === null ) this._init( builder )`.
        if self.state.borrow().camera.is_none() {
            self.init(&light, camera);
        }

        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        if let Some(own) = state.camera.as_mut().filter(|own| own.id == camera.id()) {
            // The uniforms and the fit read the camera live; the frustums wait
            // for `updateFrustums()`.
            own.near = camera.near();
            own.far = camera.far();
            own.matrix_world = camera.matrix_world();
        }
        let camera = state
            .camera
            .as_ref()
            .expect("three-rs: the camera was set by init");
        self.camera_near_value.set(vec![camera.near]);
        self.shadow_far_value
            .set(vec![self.max_far.get().min(camera.far)]);

        let (position, target_position, parent_world) = {
            let object = light.borrow();
            let target = object.light().and_then(|light| light.target.clone());
            let target_position = target.map_or(Vector3::ZERO, |target| target.borrow().position);
            let parent = object.parent.as_ref().and_then(WeakObjectRef::upgrade);
            let parent_world = parent.map_or_else(Matrix4::identity, |p| p.borrow().matrix_world);
            (object.position, target_position, parent_world)
        };
        let mut light_direction = Vector3::default();
        light_direction
            .sub_vectors(&target_position, &position)
            .normalize();

        // for each frustum we need to find its min-max box aligned with the
        // light orientation the position in _lightOrientationMatrix does not
        // matter, as we transform there and back
        let mut light_orientation = Matrix4::identity();
        light_orientation.look_at(&position, &target_position, &Vector3::new(0.0, 1.0, 0.0));
        let mut light_orientation_inverse = light_orientation;
        light_orientation_inverse.invert();
        let mut camera_to_light = Matrix4::identity();
        camera_to_light.multiply_matrices(&light_orientation_inverse, &camera.matrix_world);

        for (frustum, light) in state.frustums.iter().zip(&state.lights) {
            let (texel_width, texel_height) = with_shadow(light, |shadow| {
                let ShadowCamera::Orthographic(camera) = &shadow.camera else {
                    panic!("three-rs: a CsmShadowNode's light is a directional light");
                };
                (
                    (camera.right - camera.left) / shadow.map_size.x,
                    (camera.top - camera.bottom) / shadow.map_size.y,
                )
            });

            let light_space = frustum.to_space(&camera_to_light).vertices;
            let mut bbox = Box3::default();
            bbox.make_empty();
            for v in light_space.near.iter().chain(&light_space.far) {
                bbox.expand_by_point(v);
            }

            let mut center = bbox.get_center();
            center.z = bbox.max.z + self.light_margin.get();
            center.x = (center.x / texel_width).floor() * texel_width;
            center.y = (center.y / texel_height).floor() * texel_height;
            center.apply_matrix4(&light_orientation);

            let mut target_position = center;
            target_position.add(&light_direction);

            let target = {
                let mut object = light.borrow_mut();
                object.position = center;
                object.update_matrix_world(Some(&parent_world));
                object.light().and_then(|light| light.target.clone())
            };
            if let Some(target) = target {
                let mut target = target.borrow_mut();
                target.position = target_position;
                target.update_matrix_world(Some(&parent_world));
            }
        }

        state.lights.clone()
    }

    fn setup(
        &self,
        _shadow: &ShadowReferences,
        shadows: Vec<ShadowSetup>,
        out: &mut Vec<NodeRef>,
    ) -> NodeRef {
        // Three returns the `vec4`, which widens the whole direct term; the
        // light colour stays a `vec3` here, as in `docs/nodes.md` §43.
        if self.fade.get() {
            self.setup_fade(shadows, out).xyz()
        } else {
            self.setup_standard(shadows, out).xyz()
        }
    }

    fn cache_key(&self) -> u64 {
        u64::from(self.fade.get())
    }
}

/// Runs `f` on `light.shadow`.
fn with_shadow<T>(light: &ObjectRef, f: impl FnOnce(&mut LightShadow) -> T) -> T {
    let mut object = light.borrow_mut();
    let shadow = object
        .light_mut()
        .and_then(|light| light.shadow.as_mut())
        .expect("three-rs: a CsmShadowNode's light has a shadow");
    f(shadow)
}

/// `_getBreaks()`.
fn breaks(mode: &CsmMode, amount: usize, near: f64, far: f64) -> Vec<f64> {
    let uniform = |i: f64| (near + (far - near) * i / amount as f64) / far;
    let logarithmic = |i: f64| near * (far / near).powf(i / amount as f64) / far;
    let split = |at: &dyn Fn(f64) -> f64| {
        (1..amount)
            .map(|i| at(i as f64))
            .chain([1.0])
            .collect::<Vec<_>>()
    };

    match mode {
        CsmMode::Uniform => split(&uniform),
        CsmMode::Logarithmic => split(&logarithmic),
        CsmMode::Practical => split(&|i| lerp(uniform(i), logarithmic(i), 0.5)),
        CsmMode::Custom(callback) => callback(amount, near, far),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `_getBreaks()` of the page: near 0.1, far 1000, four cascades.
    #[test]
    fn split_modes_match_three() {
        for (mode, expected) in [
            (CsmMode::Uniform, vec![0.250075, 0.50005, 0.750025, 1.0]),
            (CsmMode::Logarithmic, vec![0.001, 0.01, 0.1, 1.0]),
            (
                CsmMode::Practical,
                vec![0.1255375, 0.255025, 0.4250125, 1.0],
            ),
            (
                CsmMode::Custom(Rc::new(|amount, _, _| {
                    (1..=amount).map(|i| i as f64 / amount as f64).collect()
                })),
                vec![0.25, 0.5, 0.75, 1.0],
            ),
        ] {
            let actual = breaks(&mode, 4, 0.1, 1000.0);
            assert_eq!(actual.len(), expected.len());
            for (actual, expected) in actual.iter().zip(&expected) {
                assert!((actual - expected).abs() < 1e-12, "{actual} {expected}");
            }
        }
    }
}
