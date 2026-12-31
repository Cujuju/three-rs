use std::rc::Rc;
use three_rs::core::{BufferAttribute, TypedArray};
use three_rs::geometries::plane_geometry;
use three_rs::materials::Side;
use three_rs::nodes::{node::SettableValue, tsl::*, Type};
use three_rs::textures::Texture;
use three_rs::{Color, InstancedMesh, Matrix4, MeshBasicNodeMaterial, ObjectRef, Vector3};

pub const CAPACITY: usize = 19;
pub const HEIGHT: f64 = 2.0;
pub const WIDTH: f64 = 1.6;
pub const GUST: f64 = 1.2;
const MASK_SIZE: u32 = 64;

// Two lobes separated by a slit in the upper half.
fn leaf_mask() -> Texture {
    let mut pixels = Vec::new();
    for row in 0..MASK_SIZE {
        for column in 0..MASK_SIZE {
            let u = (column as f64 + 0.5) / MASK_SIZE as f64;
            let v = (row as f64 + 0.5) / MASK_SIZE as f64;
            let x = (u - 0.5).abs();
            let inside = x < 0.49 - 1.4 * (v - 0.5).powi(2) && (x > 0.1 || v < 0.5);
            let alpha = if inside { 255 } else { 0 };
            pixels.extend([255, 255, 255, alpha]);
        }
    }
    Texture::data_rgba8(MASK_SIZE, MASK_SIZE, pixels)
}

pub struct Canopy {
    pub mesh: ObjectRef,
    pub mask: Texture,
    pub phase: SettableValue,
}

impl Canopy {
    pub(super) fn new() -> Self {
        let mask = leaf_mask();
        let mut geometry = plane_geometry(WIDTH, HEIGHT, 1, 8);
        let vertices = geometry.position().unwrap().count();
        geometry.set_attribute(
            "color",
            BufferAttribute::new([0.9, 1.0, 0.8].repeat(vertices), 3),
        );
        // Four phases, alternating full and half flexibility.
        const QUARTER_TURN: u16 = 1 << 14;
        let traits = (0..CAPACITY)
            .flat_map(|i| [(i % 4) as u16 * QUARTER_TURN, u16::MAX >> (i % 2)])
            .collect();
        geometry.set_attribute(
            "sway",
            BufferAttribute::from_typed_instanced(TypedArray::U16(traits), 2, true),
        );
        let sway = attribute("sway", Type::Vec2);
        let (time, phase) = uniform_settable(Type::F32, vec![0.0]);
        let weight = position_geometry().y().div(HEIGHT).add(0.5);
        let bend = time
            .add(sway.x().mul(std::f64::consts::TAU))
            .sin()
            .mul(sway.y())
            .mul(GUST)
            .mul(weight);
        let mut material = MeshBasicNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 0.85, 0.0);
        material.vertex_colors = true;
        material.map = Some(mask.clone());
        material.alpha_test = 0.5;
        material.side = Side::Double;
        // r187: positionLocal already includes the instance matrix.
        material.position_node =
            Some(position_local().add(vec3_join(vec![bend, float(0.0), float(0.0)])));
        let mesh = InstancedMesh::new(Rc::new(geometry), material, CAPACITY);
        mesh.borrow_mut().cast_shadow = true;
        let canopy = Self { mesh, mask, phase };
        canopy.place(
            &(0..CAPACITY)
                .map(|i| {
                    let row = i % 3;
                    let x = (i as f64 - (CAPACITY / 2) as f64) * 0.48;
                    let y = -0.45 + row as f64 * 0.77;
                    let size = 0.65 + 0.25 * (i as f64 * 2.3).sin();
                    plant(x, y, 0.55 * x.sin(), size, size * 1.4)
                })
                .collect::<Vec<_>>(),
        );
        canopy
    }

    pub fn place(&self, poses: &[Matrix4]) {
        assert!(poses.len() <= CAPACITY);
        let mut object = self.mesh.borrow_mut();
        let batch = object.payload.instanced_mesh_mut().unwrap();
        batch.count = poses.len();
        batch.instance_matrix.clear_update_ranges();
        for (i, pose) in poses.iter().enumerate() {
            batch.set_matrix_at(i, pose);
            batch.set_color_at(i, &Color::from_hex([0x44ca69, 0x95df68, 0x1a9780][i % 3]));
        }
        if !poses.is_empty() {
            batch.instance_matrix.add_update_range(0, poses.len() * 16);
            // A previously culled slot can differ on the GPU even when its CPU matrix is unchanged.
            batch.instance_matrix.set_needs_update();
            batch.compute_bounding_sphere();
            batch.bounding_sphere.as_mut().unwrap().radius += GUST;
        }
    }
}

pub fn plant(x: f64, y: f64, angle: f64, width: f64, height: f64) -> Matrix4 {
    let mut matrix = Matrix4::identity();
    matrix
        .make_rotation_z(angle)
        .scale(&Vector3::new(width, height, 1.0))
        .set_position(x, y, 2.0);
    matrix
}
