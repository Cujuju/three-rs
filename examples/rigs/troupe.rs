use super::{CELL_HEIGHT, CELL_WIDTH, HALF_HEIGHT, HALF_WIDTH, SIDE};
use std::{cell::RefCell, rc::Rc};
use three_rs::loaders::{GltfLoader, Ktx2Loader};
use three_rs::nodes::{node::Type, tsl::*, NodeRef};
use three_rs::objects::Skeleton;
use three_rs::textures::{DataArrayTexture, Texture};
use three_rs::{testing, InstancedMesh, Matrix4, ObjectRef};

pub struct Troupe {
    pub mesh: ObjectRef,
    pub palette: DataArrayTexture,
    pub map: Texture,
    skeleton: Rc<RefCell<Skeleton>>,
    shoulder: ObjectRef,
    angles: Vec<Option<f64>>,
}

const MATRIX_COLUMNS: u32 = 4;

impl Troupe {
    pub(super) fn load(bytes: &[u8], loader: &Ktx2Loader, parity: usize) -> Self {
        let base = testing::three_js_dir().join("examples/textures/ktx2");
        let asset = GltfLoader::parse_with_ktx2(bytes, base, loader).unwrap();
        let part = &asset.primitives[0];
        let skeleton = asset.skins[part.skin.unwrap()].clone();
        let shoulder = skeleton.borrow().get_bone_by_name("Shoulder").unwrap();
        let count = SIDE * SIDE / 2;
        let width = skeleton.borrow().bones.len() as u32 * MATRIX_COLUMNS;
        let palette = DataArrayTexture::new(
            vec![0.0; count * skeleton.borrow().bone_matrices.len()],
            width,
            1,
            count as u32,
        );
        let mut material = part.node.borrow().material().unwrap().clone();
        let map = material.map.clone().unwrap();
        material.position_node = Some(posed_position(&palette));
        let mesh = InstancedMesh::new(part.geometry.clone(), material, count);
        {
            let mut object = mesh.borrow_mut();
            object.cast_shadow = true;
            for layer in 0..count {
                let cell = layer * 2 + parity;
                let x = (cell % SIDE) as f64 + 0.5;
                let y = (cell / SIDE) as f64 + 0.5;
                let mut matrix = Matrix4::identity();
                matrix.make_translation(
                    x * CELL_WIDTH - HALF_WIDTH,
                    HALF_HEIGHT - y * CELL_HEIGHT,
                    0.0,
                );
                object.set_matrix_at(layer, &matrix);
            }
            object
                .payload
                .instanced_mesh_mut()
                .unwrap()
                .compute_bounding_sphere();
        }
        Self {
            mesh,
            palette,
            map,
            skeleton,
            shoulder,
            angles: vec![None; count],
        }
    }

    pub fn count(&self) -> usize {
        self.angles.len()
    }

    pub fn pose(&mut self, layer: usize, angle: f64) {
        if self.angles[layer] == Some(angle) {
            return;
        }
        self.shoulder.borrow_mut().set_rotation(0.0, 0.0, angle);
        let mut skeleton = self.skeleton.borrow_mut();
        skeleton.bones[0].update_matrix_world(true);
        skeleton.update();
        let matrices = &skeleton.bone_matrices;
        let start = layer * matrices.len();
        self.palette
            .with_f32_mut(|data| data[start..start + matrices.len()].copy_from_slice(matrices));
        self.palette.add_layer_update(layer as u32);
        self.angles[layer] = Some(angle);
    }
}

// Each cutout vertex has one joint of weight one. All rotations preserve the +Z normal.
fn posed_position(palette: &DataArrayTexture) -> NodeRef {
    let joint = attribute("skinIndex", Type::UVec4).x().to_int();
    let first = joint.mul(int(MATRIX_COLUMNS.into()));
    let layer = instance_index().to_int();
    let columns = (0..MATRIX_COLUMNS)
        .map(|i| {
            let coord = ivec2(first.add(int(i.into())), int(0));
            texture_load_array(palette, coord, layer.clone())
        })
        .collect();
    let bind = attribute("position", Type::Vec3);
    let posed = mat4_join(columns)
        .mul(vec4_join(vec![bind.clone(), float(1.0)]))
        .xyz();
    // positionLocal already includes the instance translation. Apply the local displacement once.
    position_local().add(posed.sub(bind))
}
