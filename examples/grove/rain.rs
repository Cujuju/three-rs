use std::rc::Rc;
use three_rs::core::{ArrayKind, StorageBufferAttribute};
use three_rs::geometries::plane_geometry;
use three_rs::materials::{BlendFactor, Blending};
use three_rs::nodes::{node::SettableValue, tsl::*, ComputeFlow, Type};
use three_rs::{Matrix4, Mesh, MeshBasicNodeMaterial, ObjectRef, Renderer, Vector3};

pub const PHASE_STEP: f64 = 0.618_034;
const MATRIX_COMPONENTS: usize = 16;
pub const COUNT: usize = 128;
pub const FALL: f64 = 6.0;
pub const WIDTH: f64 = 0.16;
pub const HEIGHT: f64 = 0.52;

pub struct Rain {
    pub mesh: ObjectRef,
    matrices: StorageBufferAttribute,
    pub transforms: StorageArray,
    pub offsets: StorageArray,
    pub wind: UniformArray,
    time: SettableValue,
    fall: ComputeFlow,
}

impl Rain {
    pub(super) fn new() -> Self {
        let matrices =
            StorageBufferAttribute::new_instanced(COUNT, MATRIX_COMPONENTS, ArrayKind::F32);
        let transforms = storage(&matrices, Type::Mat4, COUNT);
        let offsets = instanced_array(COUNT, Type::F32);
        let wind = uniform_array(Type::Vec2, vec![0.0; 4]);
        let (clock, time) = uniform_settable(Type::F32, vec![0.0]);
        let seed = instance_index().to(Type::F32).mul(PHASE_STEP);
        let distance = clock.add(seed).fract().mul(FALL);
        let fall = ComputeFlow::new(
            vec![offsets.element(instance_index()).assign(distance)],
            COUNT,
        );

        let mut material = MeshBasicNodeMaterial::new();
        material.transparent = true;
        material.depth_write = false;
        material.blending = Blending::Custom;
        material.blend_src = BlendFactor::One;
        material.blend_dst = BlendFactor::OneMinusSrcAlpha;
        let local = vec4_join(vec![position_geometry(), float(1.0)]);
        let pose = transforms.element(instance_index()).mul(local);
        let drift = wind.element_node(instance_index().bit_and(uint(1)));
        let xy = drift.sub(vec2_join(vec![
            float(0.0),
            offsets.element(instance_index()),
        ]));
        let world = pose.add(vec4_join(vec![xy, float(0.0), float(0.0)]));
        material.vertex_node = Some(
            camera_projection_matrix()
                .mul(model_view_matrix())
                .mul(world),
        );
        let radius = uv().sub(0.5).length();
        let opacity = float(0.85).mul(float(1.0).sub(smoothstep(0.15, 0.5, radius)));
        material.fragment_node = Some(vec4(0.18, 0.68, 1.0, 1.0).mul(opacity));
        let mesh = Mesh::new(Rc::new(plane_geometry(WIDTH, HEIGHT, 1, 1)), material);
        {
            let mut object = mesh.borrow_mut();
            object.payload.mesh_mut().unwrap().count = Some(COUNT);
            object.frustum_culled = false;
            object.render_order = 2.0;
        }
        Self {
            mesh,
            transforms,
            matrices,
            offsets,
            wind,
            time,
            fall,
        }
    }

    pub fn upload(&self, poses: &[Matrix4]) {
        assert!(poses.len() <= COUNT);
        self.matrices.clear_update_ranges();
        if !poses.is_empty() {
            let mut data = self.matrices.array_mut();
            for (dst, pose) in data
                .as_chunks_mut::<MATRIX_COMPONENTS>()
                .0
                .iter_mut()
                .zip(poses)
            {
                *dst = pose.elements.map(|v| v as f32);
            }
            self.matrices
                .add_update_range(0, poses.len() * MATRIX_COMPONENTS);
            self.matrices.set_needs_update();
        }
        self.mesh.borrow_mut().payload.mesh_mut().unwrap().count = Some(poses.len());
    }

    pub fn advance(&self, renderer: &mut Renderer, cycle: f64) {
        self.time.set(vec![cycle]);
        renderer.compute(&self.fall).unwrap();
    }

    pub(super) fn update(&self, renderer: &mut Renderer, phase: f64) {
        let mut poses = Vec::with_capacity(COUNT);
        for i in 0..COUNT {
            let x = (i as f64 / COUNT as f64 - 0.5) * 11.0;
            let size = 0.3 + (i % 7) as f64 * 0.08;
            let mut pose = Matrix4::identity();
            pose.make_rotation_z(-0.22 * phase.cos())
                .scale(&Vector3::new(size, size, 1.0))
                .set_position(x, FALL / 2.0, 3.0);
            poses.push(pose);
        }
        self.upload(&poses);
        self.wind
            .set_values(vec![phase.sin(), 0.0, phase.cos(), 0.0]);
        self.advance(renderer, phase / std::f64::consts::TAU);
    }
}
