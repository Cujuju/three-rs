//! Port of `three.js/examples/jsm/tsl/display/GodraysNode.js` — volumetric
//! light shafts ray-marched through a point or directional light's shadow map.
//!
//! `godrays( depthNode, camera, light )` owns one render target at half the
//! drawing buffer. Per pixel, its quad reconstructs the world position from the
//! scene depth, clips the camera ray against the six planes of the shadow
//! camera's reach (the `far`-sized box around a point light, the shadow
//! camera's frustum for a directional one), and marches between the two ends,
//! sampling the shadow map at every step: a lit step adds
//! `density`-scaled in-scattering, fading with distance from the light. The
//! sum goes through `1 - exp( -illum )`, clamped to `maxDensity`, into the
//! red, green and blue channels; alpha carries the scene depth.
//!
//! Faithful quirks — the WGSL is three's, so they are kept:
//!
//! * `worldPosition = cameraMatrixWorld.mul( viewPosition )` is a `vec4`, and
//!   every `vec3` it meets is widened with a `1.0` w: `sdPlane( worldPosition,
//!   n, h )` is `dot( p, vec4( n, 1 ) ) + h`, i.e. the plane test is off by
//!   one unit, and the start/end distances are 4-D distances whose w terms
//!   cancel.
//! * The march count is `round( steps + ( steps / 8 + 2 ) · noise )`, with
//!   `raymarchSteps` a `uint` uniform that three's WGSL declares `f32`.
//!
//! * A directional light's shadow camera is orthographic, but its depth goes
//!   through `perspectiveDepthToViewZ` before it drives the attenuation.
//! * `Frustum.setFromProjectionMatrix()` is called without a coordinate
//!   system, so it takes WebGL's: the near plane of a WebGPU projection lands
//!   one frustum depth in front of the shadow camera's.
//!
//! Divergences that do not reach the WGSL:
//!
//! * The input is the pass's depth texture, not a node; the camera is the
//!   pass's. [`GodraysNode`] runs the pass's `updateBefore()` first, as
//!   [`TraaNode`](super::TraaNode) does, so the depth it marches is this
//!   frame's.
//! * The shadow map is [`LightShadow::point_depth_texture`](crate::lights::LightShadow::point_depth_texture)
//!   or [`LightShadow::depth_texture`](crate::lights::LightShadow::depth_texture),
//!   which the renderer draws the light's shadow into. Three reads
//!   `light.shadow.map.depthTexture` during `setup()`; `shadow.map` was
//!   assigned by `ShadowNode.setupShadow()` when the first material the light
//!   shines on was built, not by a shadow render.
//! * `setSize()` clamps each side to at least one texel. Three's
//!   `Math.round( resolutionScale * size )` has no clamp, so a scale that
//!   rounds to 0 asks for an empty target; `BilateralBlurNode` does clamp.
//!
//! Not ported: the shared
//! `builder.getSharedContext()` the material is given, which the port's
//! per-material builds have no use for.

use std::cell::RefCell;
use std::rc::Rc;

use super::depth_aware_blend::camera_reference;
use super::viewport_depth::sample_scene_depth;
use crate::cameras::{PerspectiveCamera, RenderCamera};
use crate::lights::LightKind;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, CoordinateSystem, Frustum, Matrix4, Vector3};
use crate::nodes::frame::register_texture_update;
use crate::nodes::node::{LiveValue, SettableValue, Type, UniformGroup, UniformSource};
use crate::nodes::tsl::{
    block, boolean, cube_depth_texture_compare, distance, dot, exp, float, frag_coord,
    get_view_position, if_else, if_then, int, interleaved_gradient_noise, loop_n, max, mix,
    perspective_depth_to_view_z, round, shadow_map_compare, texture_default, to_const, to_var,
    uniform, uniform_array_live, uniform_settable, uv, vec2, vec2_join, vec3_join, vec4, vec4_join,
    view_z_to_perspective_depth, UniformArray,
};
use crate::nodes::{NodeRef, NodeUpdate, NodeUpdateType};
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{CubeDepthTexture, DepthTexture, Texture, TextureFilter, TextureType};

/// `_DIRECTIONS` — the six face normals of the shadow box, in three's order.
const DIRECTIONS: [[f64; 3]; 6] = [
    [1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
];

/// `godrays( depthNode, camera, light )` — see the module docs.
///
/// `depth` is the scene pass's depth attachment, `camera` the pass's camera
/// and `light` a shadow-casting `PointLight` or `DirectionalLight`.
pub fn godrays(
    depth: &DepthTexture,
    camera: Rc<RefCell<PerspectiveCamera>>,
    light: &crate::core::ObjectRef,
) -> GodraysNode {
    GodraysNode::new(depth, camera, light)
}

/// `GodraysNode` — a handle; the state is shared with the renderer's
/// update-before registry.
pub struct GodraysNode(Rc<GodraysState>);

/// What a [`GodraysNode`] shares with the renderer.
pub(crate) struct GodraysState {
    /// `this.depthNode.value`, whose pass renders the scene.
    depth: DepthTexture,
    /// `this._camera`.
    camera: Rc<RefCell<PerspectiveCamera>>,
    /// `this._light`.
    light: crate::core::ObjectRef,
    /// `this._godraysRenderTarget`.
    target: RenderTarget,
    /// The graph survives disposal. Each new quad has its own material id.
    material: MeshBasicNodeMaterial,
    quad: RefCell<Option<QuadMesh>>,
    /// `this.resolutionScale`.
    resolution_scale: f64,
    /// `this._cameraMatrixWorld`.
    camera_matrix_world: SettableValue,
    /// `this._cameraProjectionMatrixInverse`.
    camera_projection_matrix_inverse: SettableValue,
    /// `this._cameraPosition`.
    camera_position: SettableValue,
    /// `this._fNormals.array`, padded to four floats an element.
    f_normals: Rc<RefCell<Vec<f64>>>,
    /// `this._fConstants.array`, padded likewise.
    f_constants: Rc<RefCell<Vec<f64>>>,
    /// `this._textureNode` — `passTexture( this, target.texture )`.
    node: NodeRef,
    /// `this.raymarchSteps`.
    raymarch_steps: SettableValue,
    /// `this.density`.
    density: SettableValue,
    /// `this.maxDensity`.
    max_density: SettableValue,
    /// `this.distanceAttenuation`.
    distance_attenuation: SettableValue,
}

/// What `inShadow( worldPos )` samples, by light type.
enum ShadowInput {
    /// `isPointLight`: the cube map around `lightPosition( light )`.
    Point {
        map: CubeDepthTexture,
        light_position: NodeRef,
    },
    /// `isDirectionalLight`: the map `lightShadowMatrix( light )` projects to.
    Directional {
        map: DepthTexture,
        shadow_matrix: NodeRef,
    },
}

/// The nodes the `godrays` `Fn` reads.
struct Inputs<'a> {
    depth: &'a DepthTexture,
    camera_near: NodeRef,
    camera_far: NodeRef,
    shadow: ShadowInput,
    camera_matrix_world: NodeRef,
    camera_projection_matrix_inverse: NodeRef,
    camera_position: NodeRef,
    shadow_camera_near: NodeRef,
    shadow_camera_far: NodeRef,
    f_normals: UniformArray,
    f_constants: UniformArray,
    raymarch_steps: NodeRef,
    density: NodeRef,
    max_density: NodeRef,
    distance_attenuation: NodeRef,
}

/// `reference( name, 'float', light.shadow.camera )`, read at draw time.
fn shadow_camera_reference(light: &crate::core::ObjectRef, far: bool) -> NodeRef {
    let light = light.downgrade();
    uniform(
        UniformSource::Live(LiveValue::new(move || {
            let light = light
                .upgrade()
                .expect("three-rs: a GodraysNode outlived its light");
            let object = light.borrow();
            let shadow = object
                .light()
                .and_then(|light| light.shadow.as_ref())
                .expect("three-rs: godrays() wants a shadow-casting light");
            vec![if far {
                shadow.camera.far()
            } else {
                shadow.camera.near()
            }]
        })),
        Type::F32,
        UniformGroup::Object,
        None,
    )
}

/// `lightPosition( light )` — the light's world position, a render-group
/// uniform updated per render.
fn light_position(light: &crate::core::ObjectRef) -> NodeRef {
    let light = light.downgrade();
    uniform(
        UniformSource::Live(LiveValue::new(move || {
            let light = light
                .upgrade()
                .expect("three-rs: a GodraysNode outlived its light");
            let e = light.borrow().matrix_world.elements;
            vec![e[12], e[13], e[14]]
        })),
        Type::Vec3,
        UniformGroup::Render,
        None,
    )
}

/// `lightShadowMatrix( light )` — `light.shadow.matrix`, a render-group
/// uniform updated per render.
fn light_shadow_matrix(light: &crate::core::ObjectRef) -> NodeRef {
    let light = light.downgrade();
    uniform(
        UniformSource::Live(LiveValue::new(move || {
            let light = light
                .upgrade()
                .expect("three-rs: a GodraysNode outlived its light");
            let object = light.borrow();
            object
                .light()
                .and_then(|light| light.shadow.as_ref())
                .expect("three-rs: godrays() wants a shadow-casting light")
                .matrix
                .elements
                .to_vec()
        })),
        Type::Mat4,
        UniformGroup::Render,
        None,
    )
}

/// `light.shadow.map.depthTexture` and the uniform that leads into it.
///
/// Panics on any other light, as three's `setup()` throws "Unsupported light
/// type.".
fn shadow_input(light_ref: &crate::core::ObjectRef) -> ShadowInput {
    let mut object = light_ref.borrow_mut();
    let light = object
        .light_mut()
        .expect("three-rs: godrays() wants a light");
    let kind = light.kind;
    let shadow = light.shadow.as_mut();
    let shadow = || shadow.expect("three-rs: godrays() wants a shadow-casting light");
    match kind {
        LightKind::Point => ShadowInput::Point {
            map: shadow().point_depth_texture(),
            light_position: light_position(light_ref),
        },
        LightKind::Directional => ShadowInput::Directional {
            map: shadow().depth_texture(),
            shadow_matrix: light_shadow_matrix(light_ref),
        },
        _ => panic!("three-rs: GodraysNode supports point and directional lights only"),
    }
}

impl GodraysNode {
    /// `new GodraysNode( depthNode, camera, light )`, with the material
    /// `setup()` gives it.
    pub fn new(
        depth: &DepthTexture,
        camera: Rc<RefCell<PerspectiveCamera>>,
        light: &crate::core::ObjectRef,
    ) -> Self {
        let shadow = shadow_input(light);

        // `new RenderTarget( 1, 1, { depthBuffer: false } )`.
        let target = RenderTarget::new_with_options(
            1,
            1,
            RenderTargetOptions {
                texture_type: TextureType::UnsignedByte,
                samples: 0,
                depth_buffer: false,
                min_filter: TextureFilter::Linear,
                mag_filter: TextureFilter::Linear,
            },
        )
        .expect("three-rs: the godrays target is a colour type");

        let identity = crate::math::Matrix4::identity().elements.to_vec();
        let (camera_matrix_world, camera_matrix_world_value) =
            uniform_settable(Type::Mat4, identity.clone());
        let (camera_projection_matrix_inverse, camera_projection_matrix_inverse_value) =
            uniform_settable(Type::Mat4, identity);
        let (camera_position, camera_position_value) =
            uniform_settable(Type::Vec3, vec![0.0, 0.0, 0.0]);
        // `uniform( uint( 60 ) )`, declared `f32` by three's WGSL.
        let (raymarch_steps, raymarch_steps_value) = uniform_settable(Type::F32, vec![60.0]);
        let (density, density_value) = uniform_settable(Type::F32, vec![0.7]);
        let (max_density, max_density_value) = uniform_settable(Type::F32, vec![0.5]);
        let (distance_attenuation, distance_attenuation_value) =
            uniform_settable(Type::F32, vec![2.0]);

        let f_normals_values = Rc::new(RefCell::new(vec![0.0; 24]));
        let f_constants_values = Rc::new(RefCell::new(vec![0.0; 24]));
        let f_normals = {
            let values = f_normals_values.clone();
            uniform_array_live(6, move || values.borrow().clone())
        };
        let f_constants = {
            let values = f_constants_values.clone();
            uniform_array_live(6, move || values.borrow().clone())
        };

        let fragment = godrays_fragment(&Inputs {
            depth,
            camera_near: camera_reference(&camera, |c| c.near),
            camera_far: camera_reference(&camera, |c| c.far),
            shadow,
            camera_matrix_world,
            camera_projection_matrix_inverse,
            camera_position,
            shadow_camera_near: shadow_camera_reference(light, false),
            shadow_camera_far: shadow_camera_reference(light, true),
            f_normals,
            f_constants,
            raymarch_steps,
            density,
            max_density,
            distance_attenuation,
        });

        let mut material = MeshBasicNodeMaterial::new();
        material.name = "Godrays".into();
        material.fragment_node = Some(fragment);

        let node = to_var(None, texture_default(&target.texture()));
        let state = Rc::new(GodraysState {
            depth: depth.clone(),
            camera,
            light: light.clone(),
            target,
            material,
            quad: RefCell::new(None),
            resolution_scale: 0.5,
            camera_matrix_world: camera_matrix_world_value,
            camera_projection_matrix_inverse: camera_projection_matrix_inverse_value,
            camera_position: camera_position_value,
            f_normals: f_normals_values,
            f_constants: f_constants_values,
            node,
            raymarch_steps: raymarch_steps_value,
            density: density_value,
            max_density: max_density_value,
            distance_attenuation: distance_attenuation_value,
        });
        register_texture_update(state.target.texture().id(), &state);
        Self(state)
    }

    /// `godraysNode.getTextureNode()` — the rays, for the graph downstream.
    pub fn node(&self) -> NodeRef {
        self.0.node.clone()
    }

    /// `this._godraysRenderTarget.texture`.
    pub fn texture(&self) -> Texture {
        self.0.target.texture()
    }

    /// `godraysNode.raymarchSteps` — the base step count (60).
    pub fn raymarch_steps(&self) -> &SettableValue {
        &self.0.raymarch_steps
    }

    /// `godraysNode.density` (0.7).
    pub fn density(&self) -> &SettableValue {
        &self.0.density
    }

    /// `godraysNode.maxDensity` (0.5).
    pub fn max_density(&self) -> &SettableValue {
        &self.0.max_density
    }

    /// `godraysNode.distanceAttenuation` (2).
    pub fn distance_attenuation(&self) -> &SettableValue {
        &self.0.distance_attenuation
    }

    /// The quad material, for `examples/dump_wgsl.rs`.
    #[doc(hidden)]
    pub fn quad_material(&self) -> &MeshBasicNodeMaterial {
        &self.0.material
    }

    /// Release the target storage and quad material. The next draw recreates
    /// them without changing the texture handle used by downstream nodes.
    pub fn dispose(&self) {
        self.0.quad.borrow_mut().take();
        self.0.target.set_size(1, 1);
        self.texture().clear_gpu();
    }

    /// `GodraysNode.setSize( width, height )`.
    pub fn set_size(&self, width: u32, height: u32) {
        self.0.set_size(width, height);
    }
}

impl GodraysState {
    /// `Math.round( resolutionScale * size )`, clamped to one texel — three
    /// does not clamp (see the module's divergences).
    fn set_size(&self, width: u32, height: u32) {
        let scale = |size: u32| ((self.resolution_scale * size as f64).round() as u32).max(1);
        self.target.set_size(scale(width), scale(height));
    }

    /// `GodraysNode._updateLightParams()`: the six planes of the shadow
    /// camera's reach, normals outward.
    fn update_light_params(&self) {
        let object = self.light.borrow();
        let light = object
            .light()
            .expect("three-rs: godrays() wants a shadow-casting light");
        let camera = &light
            .shadow
            .as_ref()
            .expect("three-rs: godrays() wants a shadow-casting light")
            .camera;
        let planes = if light.kind == LightKind::Point {
            point_light_planes(object.position, camera.far())
        } else {
            directional_light_planes(camera.projection_matrix(), &camera.matrix_world_inverse())
        };

        let mut normals = self.f_normals.borrow_mut();
        let mut constants = self.f_constants.borrow_mut();
        for (i, (normal, constant)) in planes.into_iter().enumerate() {
            normals[i * 4..i * 4 + 4].copy_from_slice(&[normal.x, normal.y, normal.z, 0.0]);
            constants[i * 4..i * 4 + 4].copy_from_slice(&[constant, 0.0, 0.0, 0.0]);
        }
    }
}

/// `_updateLightParams()`, point-light branch: plane `i` has normal
/// `_DIRECTIONS[ i ]` and passes through `light.position + direction · far` —
/// the light's *local* position, as in three.
fn point_light_planes(position: Vector3, far: f64) -> [(Vector3, f64); 6] {
    DIRECTIONS.map(|d| {
        let normal = Vector3::new(d[0], d[1], d[2]);
        let mut point = position;
        point.add_scaled_vector(&normal, far);
        // `Plane.setFromNormalAndCoplanarPoint()`: `constant = - point ·
        // normal`.
        (normal, -point.dot(&normal))
    })
}

/// `_updateLightParams()`, directional-light branch: the shadow camera's
/// frustum planes, negated to face outward. The coordinate system is three's
/// default — see the module docs.
fn directional_light_planes(
    projection: Matrix4,
    matrix_world_inverse: &Matrix4,
) -> [(Vector3, f64); 6] {
    let mut matrix = projection;
    matrix.multiply(matrix_world_inverse);
    let mut frustum = Frustum::default();
    frustum.set_from_projection_matrix(&matrix, CoordinateSystem::WebGl, false);
    frustum.planes.map(|plane| {
        let n = plane.normal;
        (Vector3::new(-n.x, -n.y, -n.z), -plane.constant)
    })
}

impl NodeUpdate for GodraysState {
    /// `this.updateBeforeType = NodeUpdateType.FRAME`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    /// `GodraysNode.updateBefore( frame )`.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        // The scene pass first — see the module docs.
        if let Some(pass) = crate::nodes::frame::texture_update(self.depth.id()) {
            renderer.update_before_node(&pass);
        }

        // `RendererUtils.resetRendererState( renderer, _rendererState )`.
        let mut renderer = renderer.reset_state();

        let (width, height) = renderer.drawing_buffer_size();
        self.set_size(width, height);

        self.update_light_params();
        {
            // `uniform( camera.matrixWorld )` and `uniform(
            // camera.projectionMatrixInverse )` hold the camera's own
            // matrices; the port copies them here, before the one draw that
            // reads them.
            let camera = self.camera.borrow();
            let world = RenderCamera::matrix_world(&*camera);
            self.camera_matrix_world.set(world.elements.to_vec());
            self.camera_projection_matrix_inverse
                .set(camera.projection_matrix_inverse.elements.to_vec());
            // `_cameraPosition.value.setFromMatrixPosition( camera.matrixWorld
            // )`.
            let e = world.elements;
            self.camera_position.set(vec![e[12], e[13], e[14]]);
        }

        // `renderer.setClearColor( 0xffffff, 1 )`.
        renderer.set_clear_color(Color::new(1.0, 1.0, 1.0), 1.0);

        renderer.set_render_target(Some(self.target.clone()));
        let mut quad = self.quad.borrow_mut();
        renderer.render_quad(quad.get_or_insert_with(|| QuadMesh::new(self.material.clone())));

        // `RendererUtils.restoreRendererState( renderer, _rendererState )`.
        drop(renderer);
        true
    }
}

/// `inShadow( worldPos )` — the statements to run and the `vec2( shadowed,
/// distance )` they leave.
fn in_shadow(inputs: &Inputs<'_>, world_pos: &NodeRef) -> (Vec<NodeRef>, NodeRef) {
    let near = inputs.shadow_camera_near.clone();
    let far = inputs.shadow_camera_far.clone();
    match &inputs.shadow {
        ShadowInput::Point {
            map,
            light_position,
        } => {
            let light_to_pos = to_const(None, world_pos.sub(light_position.clone()));
            let shadow_position_abs = to_const(None, light_to_pos.abs());
            let view_z = shadow_position_abs
                .x()
                .max(shadow_position_abs.y())
                .max(shadow_position_abs.z())
                .negate();
            let depth = view_z_to_perspective_depth(view_z.clone(), near, far);
            let result = cube_depth_texture_compare(map, light_to_pos, depth);
            let info = vec2_join(vec![result.one_minus().add(float(0.005)), view_z.negate()]);
            (Vec::new(), info)
        }
        ShadowInput::Directional { map, shadow_matrix } => {
            // `computeShadowCoord( worldPos )`.
            let shadow_position = shadow_matrix.clone().mul(world_pos.clone());
            let projected = shadow_position.xyz().div(shadow_position.w());
            let coord = to_const(
                None,
                vec3_join(vec![
                    projected.x(),
                    projected.y().one_minus(),
                    projected.z(),
                ]),
            );
            let within = |v: NodeRef| {
                (
                    v.clone().greater_than_equal(float(0.0)),
                    v.less_than_equal(float(1.0)),
                )
            };
            let (x0, x1) = within(coord.x());
            let (y0, y1) = within(coord.y());
            let (z0, z1) = within(coord.z());
            let frustum_test = x0.and(x1).and(y0).and(y1).and(z0).and(z1);

            // Fully shadowed outside the map, so no light is gathered there.
            let info = to_var(None, vec2(1.0, 0.0));
            let sample = if_then(
                frustum_test.equal(boolean(true)),
                vec![{
                    let result = shadow_map_compare(map, coord.xy(), coord.z());
                    let view_z = perspective_depth_to_view_z(coord.z(), near, far);
                    info.assign(vec2_join(vec![result.one_minus(), view_z.negate()]))
                }],
            );
            (vec![coord, info.clone(), sample], info)
        }
    }
}

/// The `godrays` `Fn` of `GodraysNode.setup()`.
fn godrays_fragment(inputs: &Inputs<'_>) -> NodeRef {
    let uv_node = uv();
    let camera_position = inputs.camera_position.clone();
    let f_normals = &inputs.f_normals;
    let f_constants = &inputs.f_constants;

    // `sdPlane( p, n, h )`: `dot( p, n ) + h`.
    let sd_plane = |p: NodeRef, i: &NodeRef| {
        dot(p, f_normals.element_xyz(i.clone())).add(f_constants.element_x(i.clone()))
    };
    // `intersectRayPlane( rayOrigin, rayDirection, n, h )`.
    let intersect_ray_plane = |origin: NodeRef, direction: NodeRef, i: &NodeRef| {
        let denom = dot(f_normals.element_xyz(i.clone()), direction);
        sd_plane(origin, i).div(denom).negate()
    };

    let output = to_var(None, vec4(0.0, 0.0, 0.0, 1.0));
    let is_early_out = to_var(None, boolean(false));
    let depth = to_const(
        None,
        sample_scene_depth(
            inputs.depth,
            uv_node.clone(),
            inputs.camera_near.clone(),
            inputs.camera_far.clone(),
        ),
    );
    let view_position = to_const(
        None,
        get_view_position(
            uv_node,
            depth.clone(),
            inputs.camera_projection_matrix_inverse.clone(),
        ),
    );
    // A `vec4` — see the module docs.
    let world_position = to_var(
        None,
        inputs
            .camera_matrix_world
            .clone()
            .mul(view_position.clone()),
    );

    let in_box_dist = to_var(None, float(-10000.0));
    let in_box = loop_n("i", int(6), |i| {
        vec![in_box_dist.assign(max(
            in_box_dist.clone(),
            sd_plane(camera_position.clone(), i),
        ))]
    });
    let start_position = to_var(None, camera_position.clone());

    // The ray target is outside the shadow box: move it to the nearest point
    // on the box, to avoid marching through unlit space.
    let clip_end = loop_n("i", int(6), |i| {
        let direction = to_const(None, world_position.sub(camera_position.clone()));
        let t = intersect_ray_plane(camera_position.clone(), direction.clone(), i);
        vec![if_then(
            sd_plane(world_position.clone(), i).greater_than(float(0.0)),
            vec![
                direction.clone(),
                world_position.assign(camera_position.clone().add(t.mul(direction))),
            ],
        )]
    });

    // Otherwise find where the ray enters the shadow box (`startPosition`).
    let direction = to_const(None, world_position.sub(camera_position.clone()));
    let min_t = to_var(None, float(10000.0));
    let entry = loop_n("i", int(6), |i| {
        let t = intersect_ray_plane(camera_position.clone(), direction.clone(), i);
        vec![if_then(
            t.less_than(min_t.clone()).and(t.greater_than(float(0.0))),
            vec![min_t.assign(t)],
        )]
    });
    let end_in_box_dist = to_var(None, float(-10000.0));
    let end_in_box = loop_n("i", int(6), |i| {
        vec![end_in_box_dist.assign(max(
            end_in_box_dist.clone(),
            sd_plane(world_position.clone(), i),
        ))]
    });
    let min_t2 = to_var(None, float(10000.0));
    let exit = loop_n("i", int(6), |i| {
        let t = intersect_ray_plane(start_position.clone(), direction.clone(), i);
        vec![if_then(
            sd_plane(world_position.clone(), i).greater_than(float(0.0)),
            vec![if_then(
                t.less_than(min_t2.clone()).and(t.greater_than(float(0.0))),
                vec![min_t2.assign(t)],
            )],
        )]
    });
    let clip_exit = if_then(
        end_in_box_dist.greater_than_equal(float(0.0)),
        vec![
            min_t2.clone(),
            exit,
            if_then(
                min_t2.less_than(distance(world_position.clone(), start_position.clone())),
                vec![world_position.assign(
                    start_position
                        .clone()
                        .add(min_t2.clone().mul(direction.clone())),
                )],
            ),
        ],
    );
    let found_entry = if_else(
        min_t.equal(float(10000.0)),
        vec![is_early_out.assign(boolean(true))],
        vec![
            start_position.assign(
                camera_position
                    .clone()
                    .add(min_t.clone().add(float(0.001)).mul(direction.clone())),
            ),
            end_in_box_dist.clone(),
            end_in_box,
            clip_exit,
        ],
    );
    let clip = if_else(
        in_box_dist.less_than(float(0.0)),
        vec![clip_end],
        vec![direction.clone(), min_t.clone(), entry, found_entry],
    );

    // The march.
    let illum = to_var(None, float(0.0));
    let noise = to_const(None, interleaved_gradient_noise(frag_coord().xy()));
    let steps = inputs.raymarch_steps.clone();
    let samples_float = to_const(
        None,
        round(
            steps
                .clone()
                .add(steps.div(float(8.0)).add(float(2.0)).mul(noise.clone())),
        ),
    );
    let samples = to_const(None, samples_float.to(Type::U32));
    let march = loop_n("i", samples.clone(), |i| {
        let sample_pos = to_const(
            None,
            mix(
                start_position.clone(),
                world_position.clone(),
                i.to(Type::F32).div(samples_float.clone()),
            ),
        );
        let (mut statements, shadow_info) = in_shadow(inputs, &sample_pos);

        let shadow_amount = to_const(None, shadow_info.x().one_minus());
        statements.push(
            illum.add_assign(
                shadow_amount
                    .mul(
                        distance(start_position.clone(), world_position.clone())
                            .mul(inputs.density.clone().div(float(100.0))),
                    )
                    .mul(
                        shadow_info
                            .y()
                            .div(inputs.shadow_camera_far.clone())
                            .one_minus()
                            .pow(inputs.distance_attenuation.clone()),
                    ),
            ),
        );
        statements
    });
    let shade = if_then(
        is_early_out.equal(boolean(false)),
        vec![
            illum.clone(),
            noise,
            samples_float.clone(),
            samples,
            march,
            illum.div_assign(samples_float),
            output.assign(vec4_join(vec![
                exp(illum.negate())
                    .one_minus()
                    .clamp(float(0.0), inputs.max_density.clone())
                    .to(Type::Vec3),
                depth.clone(),
            ])),
        ],
    );

    block(
        vec![
            output.clone(),
            is_early_out,
            depth,
            view_position,
            world_position,
            in_box_dist,
            in_box,
            start_position,
            clip,
            shade,
        ],
        output,
    )
}
