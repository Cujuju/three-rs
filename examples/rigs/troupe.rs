use super::{skin, CELL_HEIGHT, CELL_WIDTH, HALF_HEIGHT, HALF_WIDTH, SIDE};
use std::{cell::RefCell, rc::Rc};
use three_rs::core::BufferAttribute;
use three_rs::loaders::{GltfLoader, Ktx2Loader};
use three_rs::objects::Skeleton;
use three_rs::textures::{DataArrayTexture, Texture};
use three_rs::{InstancedMesh, Matrix4, ObjectRef, Vector3};

pub struct Troupe {
    pub meshes: Vec<ObjectRef>,
    pub palette: DataArrayTexture,
    pub map: Texture,
    skeleton: Rc<RefCell<Skeleton>>,
    slots: Rc<BufferAttribute>,
    angles: Vec<Option<(f64, f64)>>,
}

const LIVE: usize = SIDE * SIDE / 2;
const CAPACITY: usize = LIVE + 1;

fn placement(cell: usize) -> Matrix4 {
    let x = (cell % SIDE) as f64 + 0.5;
    let y = (cell / SIDE) as f64 + 0.5;
    let fraction = cell as f64 / (SIDE * SIDE - 1) as f64;
    let yaw = std::f64::consts::FRAC_PI_6 * (1.0 - 2.0 * fraction);
    let scale = 0.8 + 0.2 * fraction;
    let mut matrix = Matrix4::identity();
    matrix
        .make_rotation_y(yaw)
        .scale(&Vector3::new(scale, scale, scale));
    matrix.set_position(
        x * CELL_WIDTH - HALF_WIDTH,
        HALF_HEIGHT - y * CELL_HEIGHT,
        0.0,
    );
    matrix
}

impl Troupe {
    pub(super) fn load(bytes: &[u8], loader: &Ktx2Loader, parity: usize) -> Self {
        let asset = GltfLoader::parse_with_ktx2(bytes, Default::default(), loader).unwrap();
        let skeleton = asset.skins[0].clone();
        let width = skeleton.borrow().bones.len() as u32 * skin::MATRIX_COLUMNS;
        let palette = DataArrayTexture::new(
            vec![0.0; LIVE * skeleton.borrow().bone_matrices.len()],
            width,
            1,
            LIVE as u32,
        );
        let slots = Rc::new(BufferAttribute::new_instanced(
            (0..CAPACITY).map(|i| (i % LIVE) as f32).collect(),
            1,
        ));
        let mut meshes = Vec::new();
        for part in &asset.primitives {
            let material = part.node.borrow().material().unwrap().clone();
            let mesh = InstancedMesh::new(part.geometry.clone(), material, CAPACITY);
            let position = skin::skin(&mesh, &palette, &slots);
            {
                let mut object = mesh.borrow_mut();
                object.cast_shadow = true;
                let instances = object.payload.instanced_mesh_mut().unwrap();
                instances.mesh.material.as_mut().unwrap().position_node = Some(position);
                instances.count = LIVE;
                for i in 0..LIVE {
                    instances.set_matrix_at(i, &placement(i * 2 + parity));
                }
                instances.compute_bounding_sphere();
            }
            meshes.push(mesh);
        }
        let map = meshes[0].borrow().material().unwrap().map.clone().unwrap();
        Self {
            meshes,
            palette,
            map,
            skeleton,
            slots,
            angles: vec![None; LIVE],
        }
    }

    pub fn count(&self) -> usize {
        LIVE
    }

    pub fn set_slot(&self, instance: usize, layer: usize) {
        assert!(instance < LIVE && layer < LIVE);
        self.slots.array_mut()[instance] = layer as f32;
        self.slots.add_update_range(instance, 1);
        self.slots.set_needs_update();
    }

    pub fn pose(&mut self, layer: usize, angle: f64, twist: f64) {
        if self.angles[layer] == Some((angle, twist)) {
            return;
        }
        let mut skeleton = self.skeleton.borrow_mut();
        // The hand turns fully, with two intermediate joints along the sleeve.
        for (bone, fraction) in skeleton.bones[1..].iter().zip([1.0, 1.0 / 3.0, 2.0 / 3.0]) {
            bone.borrow_mut()
                .set_rotation(0.0, twist * fraction, angle * fraction);
        }
        skeleton.bones[0].update_matrix_world(true);
        skeleton.update();
        let matrices = &skeleton.bone_matrices;
        let start = layer * matrices.len();
        self.palette
            .with_f32_mut(|data| data[start..start + matrices.len()].copy_from_slice(matrices));
        self.palette.add_layer_update(layer as u32);
        self.angles[layer] = Some((angle, twist));
    }
}
