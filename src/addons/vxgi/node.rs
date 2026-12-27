//! `VXGINode.js`: gathers cones from the voxel volume at every pixel, into an
//! ambient occlusion and an irradiance texture.
//!
//! Differences from three:
//! - `depthNode` is the depth texture of the pre-pass, as for the display
//!   nodes in [`crate::nodes::display`];
//! - three builds the quad's material in `setup()` and points its texture
//!   nodes at a new grid. The material here is built after the volume's first
//!   update, and again for every new grid (see
//!   [`VxgiVolume::generation`]);
//! - the quad's material does not take over the shared context of the
//!   material that reads it;
//! - `dispose()`: the target, the quad and the volume are freed when the node
//!   and the textures handed out are dropped.

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::rc::Rc;

use super::cone_tracer::{
    intersect_volume, sample_radiance, ConeCount, ConeTracer, Gather, VolumeNodes,
};
use super::volume::VxgiVolume;
use crate::cameras::PerspectiveCamera;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, Vector3};
use crate::nodes::frame::register_texture_update;
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::{
    block, break_loop, discard, exp2, float, floor, get_normal_from_depth, get_view_position,
    if_else, if_then, int, interleaved_gradient_noise, length, loop_options, mix, output_struct,
    pass_depth_texture_uv, pi, screen_coordinate, texture_3d_level, texture_uv, to_const, to_var,
    uniform_settable, uv, vec2, vec4_join, SampleNode,
};
use crate::nodes::{NodeRef, NodeUpdate, NodeUpdateType, Type};
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Data3DTexture, DepthTexture, Texture, TextureFilter, TextureType};
use crate::Scene;

/// `TEMPORAL_SHIFT`: how far the noise moves per frame, in pixels.
const TEMPORAL_SHIFT: f64 = 5.588238;
/// `TEMPORAL_CYCLE`: after how many frames the noise repeats.
const TEMPORAL_CYCLE: u64 = 64;
/// The steps of the debug march.
const DEBUG_STEPS: i64 = 512;

/// `vxgi( depthNode, normalNode, scene, camera, resolution )`.
///
/// `depth` is the pre-pass's depth texture, and `normal` the view-space
/// normal at a uv, or `None` to rebuild it from the depth. `resolution` is
/// the voxel count of the scene's longest axis; three's default is 128.
///
/// The result is laid over a lit pass with
/// [`PassNode::set_context_indirect_diffuse`](crate::PassNode::set_context_indirect_diffuse):
/// the irradiance of [`gi_texture`](VxgiNode::gi_texture) in `rgb`, and one
/// minus the visibility of [`ao_texture`](VxgiNode::ao_texture) in `a`.
///
/// Works best with static geometry. A changed light is noticed; after moving
/// or adding a mesh, call
/// [`set_needs_update`](VxgiNode::set_needs_update).
pub fn vxgi(
    depth: &DepthTexture,
    normal: Option<&SampleNode>,
    scene: Rc<RefCell<Scene>>,
    camera: Rc<RefCell<PerspectiveCamera>>,
    resolution: usize,
) -> VxgiNode {
    VxgiNode::new(depth, normal, scene, camera, resolution)
}

/// `VXGINode`.
pub struct VxgiNode {
    /// `coneCount`: cones per pixel, a `uint`, 3 by default.
    pub cone_count: SettableValue,
    /// `coneAngle`: a cone's full aperture in degrees, 40 by default.
    pub cone_angle: SettableValue,
    /// `giIntensity`: the indirect light's multiplier, 1 by default.
    pub gi_intensity: SettableValue,
    /// `aoIntensity`: the exponent the visibility is raised to, 1 by default.
    pub ao_intensity: SettableValue,
    /// `aoMinVisibility`: the least visibility, 0 by default.
    pub ao_min_visibility: SettableValue,
    /// `aoDistance`: at what distance an occluder counts half, in world
    /// units, or 0 for no falloff. 1 by default.
    pub ao_distance: SettableValue,
    /// `normalOffset`: how far a cone starts off its surface, in voxels, 1.5
    /// by default.
    pub normal_offset: SettableValue,
    /// `debug`: an `int`. 1 shows the voxels' radiance in the GI texture, 2
    /// their opacity, 0 neither.
    pub debug: SettableValue,
    /// `debugLevel`: the mip level the debug view shows.
    pub debug_level: SettableValue,
    state: Rc<VxgiState>,
}

/// The node's state, shared with the renderer's update-before registry.
struct VxgiState {
    /// `depthNode.value`, whose pass comes first.
    depth: DepthTexture,
    /// `normalNode`.
    normal: Option<SampleNode>,
    scene: Rc<RefCell<Scene>>,
    camera: Rc<RefCell<PerspectiveCamera>>,
    volume: RefCell<VxgiVolume>,
    /// `_renderTarget`: `VXGI / AO` and `VXGI / GI`.
    target: RenderTarget,
    /// `_quadMesh` with `_material`, and the grid the material samples.
    quad: RefCell<Option<(u64, QuadMesh)>>,
    use_temporal_filtering: Cell<bool>,
    uniforms: Uniforms,
    frame: SettableValue,
    projection_inverse: SettableValue,
    camera_world: SettableValue,
    camera_position: SettableValue,
}

/// The node halves of every uniform the `gi` `Fn()` reads.
struct Uniforms {
    cone_count: NodeRef,
    cone_angle: NodeRef,
    gi_intensity: NodeRef,
    ao_intensity: NodeRef,
    ao_min_visibility: NodeRef,
    ao_distance: NodeRef,
    normal_offset: NodeRef,
    debug: NodeRef,
    debug_level: NodeRef,
    frame: NodeRef,
    projection_inverse: NodeRef,
    camera_world: NodeRef,
    camera_position: NodeRef,
}

impl VxgiNode {
    /// `new VXGINode( depthNode, normalNode, scene, camera, resolution )`.
    pub fn new(
        depth: &DepthTexture,
        normal: Option<&SampleNode>,
        scene: Rc<RefCell<Scene>>,
        camera: Rc<RefCell<PerspectiveCamera>>,
        resolution: usize,
    ) -> Self {
        // `new RenderTarget( 1, 1, { depthBuffer: false, count: 2 } )`, then
        // `RedFormat` / `UnsignedByteType` and `RGBAFormat` / `HalfFloatType`.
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
        .expect("three-rs: the VXGI target is a colour type");
        target.set_count(2);
        target.set_texture_name(0, "VXGI / AO");
        target.set_texture_name(1, "VXGI / GI");
        let textures = target.textures();
        textures[0].set_format(wgpu::TextureFormat::R8Unorm);
        textures[1].set_format(wgpu::TextureFormat::Rgba16Float);

        let f = |v: f64| uniform_settable(Type::F32, vec![v]);
        let (cone_count, cone_count_value) = uniform_settable(Type::U32, vec![3.0]);
        let (cone_angle, cone_angle_value) = f(40.0);
        let (gi_intensity, gi_intensity_value) = f(1.0);
        let (ao_intensity, ao_intensity_value) = f(1.0);
        let (ao_min_visibility, ao_min_visibility_value) = f(0.0);
        let (ao_distance, ao_distance_value) = f(1.0);
        let (normal_offset, normal_offset_value) = f(1.5);
        let (debug, debug_value) = uniform_settable(Type::I32, vec![0.0]);
        let (debug_level, debug_level_value) = f(0.0);
        let (frame, frame_value) = f(0.0);
        let identity = crate::math::Matrix4::identity().elements.to_vec();
        let (projection_inverse, projection_inverse_value) =
            uniform_settable(Type::Mat4, identity.clone());
        let (camera_world, camera_world_value) = uniform_settable(Type::Mat4, identity);
        let (camera_position, camera_position_value) = uniform_settable(Type::Vec3, vec![0.0; 3]);

        let state = Rc::new(VxgiState {
            depth: depth.clone(),
            normal: normal.cloned(),
            scene,
            camera,
            volume: RefCell::new(VxgiVolume::new(resolution)),
            target,
            quad: RefCell::new(None),
            use_temporal_filtering: Cell::new(true),
            uniforms: Uniforms {
                cone_count,
                cone_angle,
                gi_intensity,
                ao_intensity,
                ao_min_visibility,
                ao_distance,
                normal_offset,
                debug,
                debug_level,
                frame,
                projection_inverse,
                camera_world,
                camera_position,
            },
            frame: frame_value,
            projection_inverse: projection_inverse_value,
            camera_world: camera_world_value,
            camera_position: camera_position_value,
        });
        for texture in state.target.textures() {
            register_texture_update(texture.id(), &state);
        }
        Self {
            cone_count: cone_count_value,
            cone_angle: cone_angle_value,
            gi_intensity: gi_intensity_value,
            ao_intensity: ao_intensity_value,
            ao_min_visibility: ao_min_visibility_value,
            ao_distance: ao_distance_value,
            normal_offset: normal_offset_value,
            debug: debug_value,
            debug_level: debug_level_value,
            state,
        }
    }

    /// `volume`: the voxel volume and its settings.
    pub fn volume(&self) -> Ref<'_, VxgiVolume> {
        self.state.volume.borrow()
    }

    /// `volume`, to change its settings. Not to be held across a render.
    pub fn volume_mut(&self) -> RefMut<'_, VxgiVolume> {
        self.state.volume.borrow_mut()
    }

    /// `bounces`: how often light is bounced in the volume, on top of the
    /// bounce gathered on screen. 1 by default.
    pub fn bounces(&self) -> u32 {
        self.volume().bounces
    }

    /// `bounces = value`, which relights the volume.
    pub fn set_bounces(&self, bounces: u32) {
        let mut volume = self.volume_mut();
        volume.bounces = bounces;
        volume.lighting_needs_update = true;
    }

    /// `directionalRadiance`, off by default.
    pub fn directional_radiance(&self) -> bool {
        self.volume().directional_radiance
    }

    /// `directionalRadiance = value`: keep the coarser radiance levels per
    /// direction. A change voxelizes the scene again.
    pub fn set_directional_radiance(&self, on: bool) {
        self.volume_mut().directional_radiance = on;
    }

    /// `needsUpdate = value`: voxelize the scene again before the next frame.
    pub fn set_needs_update(&self, on: bool) {
        self.volume_mut().needs_update = on;
    }

    /// `lightingNeedsUpdate = value`: light the voxels again before the next
    /// frame. A changed light does that by itself.
    pub fn set_lighting_needs_update(&self, on: bool) {
        self.volume_mut().lighting_needs_update = on;
    }

    /// `useTemporalFiltering`, on by default.
    pub fn use_temporal_filtering(&self) -> bool {
        self.state.use_temporal_filtering.get()
    }

    /// `useTemporalFiltering = value`: move the noise every frame, for a TRAA
    /// to average.
    pub fn set_use_temporal_filtering(&self, on: bool) {
        self.state.use_temporal_filtering.set(on);
    }

    /// `getAONode()`'s texture: the visibility in `x`, 1 where nothing
    /// occludes.
    pub fn ao_texture(&self) -> Texture {
        self.state.target.textures()[0].clone()
    }

    /// `getGINode()`'s texture: the irradiance in `rgb`.
    pub fn gi_texture(&self) -> Texture {
        self.state.target.textures()[1].clone()
    }

    /// `getAONode()` at `uv()`, as the scalar a one-channel texture gives.
    pub fn ao_node(&self) -> NodeRef {
        texture_uv(&self.ao_texture(), uv()).x()
    }

    /// `getGINode()` at `uv()`.
    pub fn gi_node(&self) -> NodeRef {
        texture_uv(&self.gi_texture(), uv())
    }

    /// The `VXGI` quad's material for the volume's current grid, for the WGSL
    /// gate. The volume must have voxelized its scene.
    #[doc(hidden)]
    pub fn quad_material(&self) -> MeshBasicNodeMaterial {
        self.state.material()
    }
}

impl VxgiState {
    /// `_setupMaterial()`.
    fn material(&self) -> MeshBasicNodeMaterial {
        let mut material = MeshBasicNodeMaterial::new();
        material.name = "VXGI";
        let result = to_const(None, self.gi());
        material.fragment_node = Some(output_struct(vec![
            result.w(),
            vec4_join(vec![result.xyz(), float(1.0)]),
        ]));
        material
    }

    /// The `gi` `Fn()`: `vec4( irradiance, visibility )`.
    fn gi(&self) -> NodeRef {
        let volume = self.volume.borrow();
        let grid = "three-rs: the VXGI material follows a voxelization";
        let tracer = ConeTracer {
            volume: volume.nodes().clone(),
            opacity: volume.opacity_texture().expect(grid),
            radiance: Some(volume.radiance_texture().expect(grid)),
            directional: volume.directional_texture(),
            max_steps: 128,
        };
        let trace_distance = volume.trace_distance_node();
        self.gather(&tracer, &trace_distance)
    }

    fn gather(&self, tracer: &ConeTracer, trace_distance: &NodeRef) -> NodeRef {
        let u = &self.uniforms;
        let voxel_size = &tracer.volume.voxel_size;
        let world = |v: &NodeRef, w: f64| {
            u.camera_world
                .mul(vec4_join(vec![v.clone(), float(w)]))
                .xyz()
        };

        let depth = to_const(None, pass_depth_texture_uv(&self.depth, uv()));
        let view_position = to_const(
            None,
            get_view_position(uv(), depth.clone(), u.projection_inverse.clone()),
        );
        let world_position = to_const(None, world(&view_position, 1.0));
        let view_normal = to_const(
            None,
            match &self.normal {
                Some(normal) => normal.sample(uv()).rgb().normalize(),
                None => get_normal_from_depth(uv(), &self.depth, u.projection_inverse.clone()),
            },
        );
        let world_normal = to_const(None, world(&view_normal, 0.0).normalize());

        // Interleaved gradient noise for both values: its spatial structure
        // converges well under temporal filtering.
        let temporal_shift = to_const(None, u.frame.mul(TEMPORAL_SHIFT));
        let shifted = screen_coordinate().add(temporal_shift.clone());
        let rotation_noise = to_const(None, interleaved_gradient_noise(shifted.clone()));
        // The offset is three's literal, not a rounded pi.
        #[allow(clippy::approx_constant)]
        let elevation_offset = vec2(5.588238, 3.14159);
        let elevation_noise = to_const(
            None,
            interleaved_gradient_noise(shifted.add(elevation_offset)),
        );
        let cone_count = to_const(None, u.cone_count.clone());
        let tan_half_angle = to_const(None, u.cone_angle.mul(0.5).radians().tan());
        let origin = to_const(
            None,
            world_position.add(world_normal.mul(voxel_size.mul(u.normal_offset.clone()))),
        );

        let gathered = tracer.gather(&Gather {
            origin: &origin,
            normal: &world_normal,
            cone_count: ConeCount::Node(cone_count.clone()),
            tan_half_angle: &tan_half_angle,
            max_distance: trace_distance,
            rotation: &rotation_noise,
            elevation: &elevation_noise,
            ao_distance: Some(&u.ao_distance),
        });
        // The mean radiance over the cosine-weighted hemisphere times PI is
        // the irradiance.
        let color = to_var(None, gathered.color.mul(u.gi_intensity.mul(pi())));
        let occlusion = gathered.ao.expect("an AO distance was given");
        let ao = to_var(
            None,
            mix(
                u.ao_min_visibility.clone(),
                float(1.0),
                occlusion
                    .one_minus()
                    .clamp(0.0, 1.0)
                    .pow(u.ao_intensity.clone()),
            ),
        );

        let mut statements = vec![
            depth.clone(),
            if_then(depth.greater_than_equal(1.0), vec![discard()]),
            view_position,
            world_position.clone(),
            view_normal,
            world_normal,
            temporal_shift,
            rotation_noise,
            elevation_noise,
            cone_count,
            tan_half_angle,
            origin,
        ];
        statements.extend(gathered.statements);
        statements.extend([
            color.clone(),
            ao.clone(),
            if_then(
                u.debug.greater_than(int(0)),
                self.debug_march(tracer, &world_position, &color, &ao),
            ),
        ]);
        block(statements, vec4_join(vec![color, ao]))
    }

    /// The debug visualization: march the voxels from the camera.
    #[inline(never)]
    fn debug_march(
        &self,
        tracer: &ConeTracer,
        world_position: &NodeRef,
        color: &NodeRef,
        ao: &NodeRef,
    ) -> Vec<NodeRef> {
        let u = &self.uniforms;
        let VolumeNodes {
            bounds_min,
            volume_size,
            voxel_size,
            ..
        } = &tracer.volume;
        let opacity_texture: &Data3DTexture = &tracer.opacity;
        let radiance_texture = tracer
            .radiance
            .as_ref()
            .expect("the screen's tracer samples radiance");

        let camera_position = &u.camera_position;
        let direction = to_const(
            None,
            world_position.sub(camera_position.clone()).normalize(),
        );
        let surface_distance = to_const(None, length(world_position.sub(camera_position.clone())));
        let level = to_const(None, u.debug_level.clone());
        let texel = to_const(None, voxel_size.mul(exp2(level.clone())));
        let level_size = to_const(None, volume_size.div(texel.clone()));
        let (intersection, t_enter, t_exit) =
            intersect_volume(&tracer.volume, camera_position, &direction);
        let t_max = to_const(None, t_exit.min(surface_distance.clone()));
        let t = to_var(None, t_enter);

        let mut statements = vec![
            direction.clone(),
            surface_distance,
            level.clone(),
            texel.clone(),
            level_size.clone(),
        ];
        statements.extend(intersection);
        statements.extend([
            t_max.clone(),
            t.clone(),
            color.assign(float(0.0).to(Type::Vec3)),
            ao.assign(float(1.0)),
        ]);
        statements.push(loop_options(
            "s",
            Type::I32,
            int(0),
            int(DEBUG_STEPS),
            "<",
            |_| {
                let uvw = camera_position
                    .add(direction.mul(t.clone()))
                    .sub(bounds_min.clone())
                    .div(volume_size.clone());
                let snapped = to_const(
                    None,
                    floor(uvw.mul(level_size.clone()))
                        .add(0.5)
                        .div(level_size.clone()),
                );
                let (mut radiance, value) = sample_radiance(
                    &tracer.volume,
                    radiance_texture,
                    tracer.directional.as_ref(),
                    &snapped,
                    &level,
                    &direction,
                );
                radiance.push(if_then(
                    value.w().greater_than(0.01),
                    vec![color.assign(value.xyz().div(value.w())), break_loop()],
                ));
                let opacity = to_const(
                    None,
                    texture_3d_level(opacity_texture, snapped.clone(), level.clone()),
                );
                vec![
                    if_then(t.greater_than_equal(t_max.clone()), vec![break_loop()]),
                    snapped,
                    if_else(
                        u.debug.equal(int(1)),
                        radiance,
                        vec![
                            opacity.clone(),
                            if_then(
                                opacity.w().greater_than(0.01),
                                vec![color.assign(opacity.xyz()), break_loop()],
                            ),
                        ],
                    ),
                    t.add_assign(texel.mul(0.25)),
                ]
            },
        ));
        statements
    }
}

impl NodeUpdate for VxgiState {
    /// `updateBeforeType = NodeUpdateType.FRAME`.
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    /// `updateBefore( frame )`.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        // The pre-pass first, as `setup()` building the depth node before
        // itself orders it in three. It also renders the shadow maps the
        // injection reads. The pass that asks for the GI has it in its
        // context, which the pre-pass feeding it must not inherit.
        if let Some(pass) = crate::nodes::frame::texture_update(self.depth.id()) {
            let mut renderer = renderer.save_state();
            renderer.context_ao = None;
            renderer.context_shadow = None;
            renderer.context_indirect_specular = None;
            renderer.context_indirect_diffuse = None;
            renderer.update_before_node(&pass);
        }

        let (width, height) = renderer.drawing_buffer_size();
        let (width, height) = (width.max(1), height.max(1));
        if self.target.size() != (width, height) {
            self.target.set_size(width, height);
        }

        // Voxelization and light injection.
        self.volume
            .borrow_mut()
            .update(renderer, &self.scene.borrow());

        // The sampling code depends on the volume's directional setting, and
        // here on the grid's textures too.
        let generation = self.volume.borrow().generation();
        let mut quad = self.quad.borrow_mut();
        if quad.as_ref().is_none_or(|(built, _)| *built != generation) {
            *quad = Some((generation, QuadMesh::new(self.material())));
        }
        let (_, quad) = quad.as_ref().expect("just built");

        self.frame.set(vec![if self.use_temporal_filtering.get() {
            (renderer.node_frame().frame_id % TEMPORAL_CYCLE) as f64
        } else {
            0.0
        }]);
        {
            let camera = self.camera.borrow();
            self.projection_inverse
                .set(camera.projection_matrix_inverse.elements.to_vec());
            let world = camera.node.borrow().matrix_world;
            self.camera_world.set(world.elements.to_vec());
            let mut position = Vector3::default();
            position.set_from_matrix_position(&world);
            self.camera_position
                .set(vec![position.x, position.y, position.z]);
        }

        let mut renderer = renderer.reset_state();
        // White, for the AO attachment.
        renderer.set_clear_color(Color::new(1.0, 1.0, 1.0), 1.0);
        renderer.set_render_target(Some(self.target.clone()));
        renderer.render_quad(quad);
        renderer.set_render_target(None);
        true
    }
}
