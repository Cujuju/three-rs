//! Port of `three.js/src/objects/Skeleton.js`.
//!
//! In three `boneTexture.image.data` *is* `boneMatrices`. A
//! [`DataTexture`] owns its data here, so [`Skeleton::update`] writes both.

use crate::core::ObjectRef;
use crate::math::Matrix4;
use crate::objects::is_bone;
use crate::textures::DataTexture;

/// `class Skeleton`.
#[derive(Debug, Default)]
pub struct Skeleton {
    /// `Skeleton.bones`.
    pub bones: Vec<ObjectRef>,
    /// `Skeleton.boneInverses`.
    pub bone_inverses: Vec<Matrix4>,
    /// `Skeleton.boneMatrices` — `new Float32Array( bones.length * 16 )`,
    /// filled by [`Skeleton::update`]. [`Skeleton::compute_bone_texture`]
    /// grows it to the texture's size.
    pub bone_matrices: Vec<f32>,
    /// `Skeleton.boneTexture` — the bone matrices as a texture, four texels
    /// each. Made by [`Skeleton::compute_bone_texture`] when the skeleton is
    /// first drawn.
    pub bone_texture: Option<DataTexture>,
    /// `Skeleton.previousBoneTexture` — last frame's bone matrices, for a
    /// skeleton something has drawn into a `velocity` target. Its data is
    /// three's `Skeleton.previousBoneMatrices`.
    pub previous_bone_texture: Option<DataTexture>,
    /// `Skeleton.frame`, the renderer's "did the texture change" counter.
    pub frame: i64,
}

impl Skeleton {
    /// `new Skeleton( bones, boneInverses )`. `None` for the inverses is
    /// three.js' `boneInverses === undefined` branch, which calls
    /// `calculateInverses()`.
    pub fn new(bones: Vec<ObjectRef>, bone_inverses: Option<Vec<Matrix4>>) -> Self {
        let mut skeleton = Self {
            bones,
            bone_inverses: Vec::new(),
            bone_matrices: Vec::new(),
            bone_texture: None,
            previous_bone_texture: None,
            frame: -1,
        };

        skeleton.init(bone_inverses);
        skeleton
    }

    /// `Skeleton.init()`.
    pub fn init(&mut self, bone_inverses: Option<Vec<Matrix4>>) {
        self.bone_matrices = vec![0.0; self.bones.len() * 16];

        match bone_inverses {
            None => self.calculate_inverses(),
            Some(inverses) => {
                if inverses.len() == self.bones.len() {
                    self.bone_inverses = inverses;
                } else {
                    // `THREE.Skeleton: Number of inverse bone matrices does not
                    // match amount of bones.`
                    self.bone_inverses = vec![Matrix4::identity(); self.bones.len()];
                }
            }
        }
    }

    /// `Skeleton.calculateInverses()`.
    pub fn calculate_inverses(&mut self) {
        self.bone_inverses.clear();

        for bone in &self.bones {
            let mut inverse = bone.borrow().matrix_world;
            inverse.invert();
            self.bone_inverses.push(inverse);
        }
    }

    /// `Skeleton.pose()` — put the skeleton back into its bind pose.
    pub fn pose(&mut self) {
        // recover the bind-time world matrices
        for (bone, inverse) in self.bones.iter().zip(self.bone_inverses.iter()) {
            let mut world = *inverse;
            world.invert();
            bone.borrow_mut().matrix_world = world;
        }

        // compute the local matrices, positions, rotations and scales
        for bone in &self.bones {
            // `bone.parent && bone.parent.isBone`: a root bone's matrix is its
            // world matrix, whatever the skeleton hangs from.
            let parent_world = bone
                .parent()
                .filter(|parent| is_bone(&parent.borrow()))
                .map(|parent| parent.borrow().matrix_world);

            let matrix = match parent_world {
                Some(parent_world) => {
                    let mut inverse = parent_world;
                    inverse.invert();
                    let mut matrix = Matrix4::identity();
                    let world = bone.borrow().matrix_world;
                    matrix.multiply_matrices(&inverse, &world);
                    matrix
                }
                None => bone.borrow().matrix_world,
            };

            let mut object = bone.borrow_mut();
            object.matrix.copy(&matrix);
            let matrix = object.matrix;
            let (mut position, mut quaternion, mut scale) =
                (object.position, object.quaternion, object.scale);
            matrix.decompose(&mut position, &mut quaternion, &mut scale);
            object.position = position;
            object.quaternion = quaternion;
            object.scale = scale;
            object.sync_rotation_from_quaternion();
        }
    }

    /// `Skeleton.update()` — flatten `boneMatrix = boneWorld * boneInverse`
    /// into `boneMatrices`.
    pub fn update(&mut self) {
        let mut offset = 0;

        for (bone, inverse) in self.bones.iter().zip(self.bone_inverses.iter()) {
            // `// compute the offset between the current and the original
            // transformation`
            let world = bone.borrow().matrix_world;
            let mut matrix = Matrix4::identity();
            matrix.multiply_matrices(&world, inverse);

            for (i, value) in matrix.elements.iter().enumerate() {
                self.bone_matrices[offset + i] = *value as f32;
            }

            offset += 16;
        }

        if let Some(texture) = &self.bone_texture {
            texture.with_f32_mut(|data| data.copy_from_slice(&self.bone_matrices));
        }
    }

    /// `Skeleton.computeBoneTexture()` — four texels a matrix, in a square
    /// whose side is a multiple of 4: 8x8 holds 16 bones, 16x16 holds 64,
    /// 32x32 holds 256.
    pub fn compute_bone_texture(&mut self) {
        let size = ((self.bones.len() * 4) as f64).sqrt();
        let size = ((size / 4.0).ceil() * 4.0).max(4.0) as usize;

        self.bone_matrices.resize(size * size * 4, 0.0);
        self.bone_texture = Some(DataTexture::new_f32(
            self.bone_matrices.clone(),
            size as u32,
            size as u32,
        ));
    }

    /// `skeleton.boneTexture`, computed on first use as `Skinning.js` does.
    pub(crate) fn ensure_bone_texture(&mut self) -> DataTexture {
        if self.bone_texture.is_none() {
            self.compute_bone_texture();
        }
        self.bone_texture.clone().expect("three-rs: just computed")
    }

    /// `Skinning.js`' `setupPreviousBoneData()`: `previousBoneTexture`, seeded
    /// with the current bones on first use. Three updates the skeleton first;
    /// here it has been updated by the time a draw asks.
    pub(crate) fn ensure_previous_bone_texture(&mut self) -> DataTexture {
        let texture = self.ensure_bone_texture();
        self.previous_bone_texture
            .get_or_insert_with(|| texture.deep_clone())
            .clone()
    }

    /// `previousBoneMatrices.set( boneMatrices )`, which `Skinning.js` runs
    /// right before [`Skeleton::update`].
    pub(crate) fn roll_previous_bones(&self) {
        if let Some(texture) = &self.previous_bone_texture {
            texture.with_f32_mut(|data| data.copy_from_slice(&self.bone_matrices));
        }
    }

    /// `Skeleton.dispose()` — drops both textures.
    pub fn dispose(&mut self) {
        self.bone_texture = None;
        self.previous_bone_texture = None;
    }

    /// `Skeleton.getBoneByName( name )`.
    pub fn get_bone_by_name(&self, name: &str) -> Option<ObjectRef> {
        self.bones
            .iter()
            .find(|bone| bone.borrow().name == name)
            .cloned()
    }
}
