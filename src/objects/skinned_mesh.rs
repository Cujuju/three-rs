//! Port of `three.js/src/objects/SkinnedMesh.js`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Box3, Matrix4, Sphere, Vector3, Vector4};
use crate::objects::{InstancedBufferAttribute, Mesh, Payload, Skeleton};

/// `AttachedBindMode` / `DetachedBindMode` from `src/constants.js`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BindMode {
    /// `'attached'` — the bind matrix inverse tracks `matrixWorld`.
    #[default]
    Attached,
    /// `'detached'` — it tracks `bindMatrix`.
    Detached,
}

/// `class SkinnedMesh extends Mesh`.
///
/// The `Mesh` half is held rather than inherited, exactly as
/// [`InstancedMesh`](crate::objects::InstancedMesh) holds it, and the whole
/// struct is one node's [`Payload`] — so the renderer's tree walk finds a
/// skinned mesh wherever it hangs, and the bones (which are ordinary nodes in
/// the same tree) reach it through their shared [`Skeleton`].
#[derive(Clone)]
pub struct SkinnedMesh {
    /// The `Mesh` it extends: `geometry` and `material`.
    pub mesh: Mesh,
    /// `skinnedMesh.instanceMatrix`, 16 floats an instance: three.js' way to
    /// draw one skinned mesh many times, every copy in the same pose.
    /// `SkinnedMesh` has no such field in three.js; a page sets it next to
    /// `isInstancedMesh = true` and `count` on the object it already has
    /// (`webgpu_skinning_instancing`, "TODO: Resolve this hack"). `Some` is
    /// both of the first two here, and [`Mesh::count`] is the third.
    ///
    /// The matrices are applied after the skin, in the mesh's own space. The
    /// bounding sphere stays that of the one posed skin, as in three.js.
    pub instance_matrix: Option<InstancedBufferAttribute>,
    /// `SkinnedMesh.skeleton`.
    pub skeleton: Option<Rc<RefCell<Skeleton>>>,
    /// `SkinnedMesh.bindMode`.
    pub bind_mode: BindMode,
    /// `SkinnedMesh.bindMatrix`.
    pub bind_matrix: Matrix4,
    /// `SkinnedMesh.bindMatrixInverse`.
    ///
    /// In the default [`BindMode::Attached`] this is `matrixWorld⁻¹`, recomputed
    /// **every frame** by `Object3D.updateMatrixWorld()` — see
    /// `SkinnedMesh::update_bind_matrix_inverse`, which the tree walk calls
    /// for this payload the way three.js' `SkinnedMesh.updateMatrixWorld()`
    /// override does. A stale or identity value here scales the skin by the
    /// node's own scale and is silent.
    pub bind_matrix_inverse: Matrix4,
    /// `Mesh.boundingBox` (`SkinnedMesh.computeBoundingBox`).
    pub bounding_box: Option<Box3>,
    /// `Mesh.boundingSphere` (`SkinnedMesh.computeBoundingSphere`).
    pub bounding_sphere: Option<Sphere>,
    /// `Mesh.morphTargetInfluences`, which glTF morph animation writes into.
    /// Shared, because `SceneResolver` binds a `.morphTargetInfluences` track to
    /// it while the mesh is owned elsewhere.
    pub morph_target_influences: Rc<RefCell<Vec<f64>>>,
    /// `Mesh.morphTargetDictionary`.
    pub morph_target_dictionary: Vec<(String, usize)>,
}

impl SkinnedMesh {
    /// `new SkinnedMesh( geometry, material )`, as a scene-graph [`ObjectRef`].
    #[allow(clippy::new_ret_no_self)] // `new` mirrors three.js's constructor and returns a scene-graph `ObjectRef`, not `Self`; public API, not changing.
    pub fn new(
        geometry: Rc<BufferGeometry>,
        material: impl Into<Option<MeshBasicNodeMaterial>>,
    ) -> ObjectRef {
        let mut object = Object3D {
            object_type: "SkinnedMesh",
            ..Default::default()
        };
        object.payload = Payload::SkinnedMesh(Box::new(Self::of(geometry, material.into())));
        object.into_node()
    }

    /// The payload on its own, for a caller that already has the node —
    /// `GLTFLoader`, which builds the node from the glTF node definition first.
    pub fn of(geometry: Rc<BufferGeometry>, material: Option<MeshBasicNodeMaterial>) -> Self {
        Self {
            mesh: Mesh {
                geometry,
                material,
                materials: Vec::new(),
                morph_target_influences: Vec::new(),
                line_segments: None,
                count: None,
                is_sky_mesh: false,
            },
            instance_matrix: None,
            skeleton: None,
            bind_mode: BindMode::Attached,
            bind_matrix: Matrix4::identity(),
            bind_matrix_inverse: Matrix4::identity(),
            bounding_box: None,
            bounding_sphere: None,
            morph_target_influences: Rc::new(RefCell::new(Vec::new())),
            morph_target_dictionary: Vec::new(),
        }
    }

    /// `SkinnedMesh.geometry`.
    pub fn geometry(&self) -> &Rc<BufferGeometry> {
        &self.mesh.geometry
    }

    /// `SkinnedMesh.bind( skeleton, bindMatrix )` for a mesh that is already a
    /// node — the node is needed for three.js' `bindMatrix === undefined`
    /// branch, which updates the world matrix and takes it.
    pub fn bind(node: &ObjectRef, skeleton: Rc<RefCell<Skeleton>>, bind_matrix: Option<Matrix4>) {
        let bind_matrix = match bind_matrix {
            Some(matrix) => matrix,
            None => {
                node.update_matrix_world(true);
                skeleton.borrow_mut().calculate_inverses();
                node.borrow().matrix_world
            }
        };

        let mut object = node.borrow_mut();
        let skin = object
            .payload
            .skinned_mesh_mut()
            .expect("three-rs: SkinnedMesh::bind needs a SkinnedMesh node");
        skin.skeleton = Some(skeleton);
        skin.bind_matrix.copy(&bind_matrix);
        skin.bind_matrix_inverse.copy(&bind_matrix);
        skin.bind_matrix_inverse.invert();
    }

    /// The tail of `SkinnedMesh.updateMatrixWorld( force )`: everything after
    /// `super.updateMatrixWorld( force )`. The tree walk
    /// (`Object3D.updateMatrixWorld`) runs it for every `SkinnedMesh` payload it
    /// passes, which is what keeps `bindMatrixInverse` in step with a moving or
    /// scaled parent without the caller having to remember.
    pub(crate) fn update_bind_matrix_inverse(&mut self, matrix_world: &Matrix4) {
        match self.bind_mode {
            BindMode::Attached => {
                self.bind_matrix_inverse.copy(matrix_world);
                self.bind_matrix_inverse.invert();
            }
            BindMode::Detached => {
                self.bind_matrix_inverse.copy(&self.bind_matrix);
                self.bind_matrix_inverse.invert();
            }
        }
    }

    /// `SkinnedMesh.pose()`.
    pub fn pose(&mut self) {
        if let Some(skeleton) = &self.skeleton {
            skeleton.borrow_mut().pose();
        }
    }

    /// `SkinnedMesh.normalizeSkinWeights()`. Mutates the geometry, so it takes
    /// the geometry out of the `Rc` (three.js mutates in place; an `Rc` shared
    /// with the renderer cannot be).
    pub fn normalize_skin_weights(&mut self) {
        let mut geometry = (*self.mesh.geometry).clone();

        let Some(skin_weight) = geometry.get_attribute_mut("skinWeight") else {
            return;
        };

        let mut vector = Vector4::default();

        for i in 0..skin_weight.count() {
            vector.set(
                skin_weight.get_x(i),
                skin_weight.get_y(i),
                skin_weight.get_z(i),
                skin_weight.get_w(i),
            );

            let scale = 1.0 / vector.manhattan_length();

            if scale.is_finite() {
                vector.multiply_scalar(scale);
            } else {
                // fix gltf files with all zero weights
                vector.set(1.0, 0.0, 0.0, 0.0);
            }

            skin_weight.set_x(i, vector.x);
            skin_weight.set_y(i, vector.y);
            skin_weight.set_z(i, vector.z);
            skin_weight.set_w(i, vector.w);
        }

        self.mesh.geometry = Rc::new(geometry);
    }

    /// `SkinnedMesh.applyBoneTransform( index, target )` for a position: the
    /// four bones of vertex `index` applied to `target` in place, in local
    /// space.
    pub fn apply_bone_transform(&self, index: usize, target: &mut Vector3) {
        let base = Vector4::new(target.x, target.y, target.z, 1.0);
        if let Some((blended, _)) = self.blend_bones(index, base) {
            target
                .copy(&blended)
                .apply_matrix4(&self.bind_matrix_inverse);
        }
    }

    /// `SkinnedMesh.applyBoneTransform( index, target )` for a `Vector4`,
    /// which three.js tells apart by `target.isVector4`. `target.w` is 1 for a
    /// position and 0 for a direction (a normal or a tangent), which the
    /// bones' translations then leave alone.
    pub fn apply_bone_transform_vector4(&self, index: usize, target: &mut Vector4) {
        if let Some((blended, w)) = self.blend_bones(index, *target) {
            target.set(blended.x, blended.y, blended.z, w);
            target.apply_matrix4(&self.bind_matrix_inverse);
        }
    }

    /// The part `applyBoneTransform()` shares between its two targets: the
    /// weighted sum of `base`, bound, under each bone, and the bound vector's
    /// `w`, both still to be taken back through `bindMatrixInverse`. `None`
    /// without a skeleton or skinning attributes.
    fn blend_bones(&self, index: usize, mut base: Vector4) -> Option<(Vector3, f64)> {
        let skeleton = self.skeleton.as_ref()?.borrow();
        let skin_index = self.mesh.geometry.get_attribute("skinIndex")?;
        let skin_weight = self.mesh.geometry.get_attribute("skinWeight")?;

        base.apply_matrix4(&self.bind_matrix);

        let mut target = Vector3::ZERO;

        for i in 0..4 {
            let weight = skin_weight.get_component(index, i);

            if weight != 0.0 {
                let bone_index = skin_index.get_component(index, i) as usize;

                let mut vector = base;
                vector
                    .apply_matrix4(&skeleton.bone_inverses[bone_index])
                    .apply_matrix4(&skeleton.bones[bone_index].borrow().matrix_world);

                target.add_scaled_vector(&Vector3::new(vector.x, vector.y, vector.z), weight);
            }
        }

        Some((target, base.w))
    }

    /// `SkinnedMesh.computeBoundingBox()`.
    pub fn compute_bounding_box(&mut self) {
        let Some(position) = self.mesh.geometry.readable_position() else {
            return;
        };
        let count = position.count();

        let mut bounding_box = Box3::default();
        bounding_box.make_empty();

        for i in 0..count {
            let mut vertex = Vector3::new(position.get_x(i), position.get_y(i), position.get_z(i));
            self.apply_bone_transform(i, &mut vertex);
            bounding_box.expand_by_point(&vertex);
        }

        self.bounding_box = Some(bounding_box);
    }

    /// `SkinnedMesh.computeBoundingSphere()`.
    pub fn compute_bounding_sphere(&mut self) {
        let Some(position) = self.mesh.geometry.readable_position() else {
            return;
        };
        let count = position.count();

        let mut bounding_sphere = Sphere::default();
        bounding_sphere.make_empty();

        for i in 0..count {
            let mut vertex = Vector3::new(position.get_x(i), position.get_y(i), position.get_z(i));
            self.apply_bone_transform(i, &mut vertex);
            bounding_sphere.expand_by_point(&vertex);
        }

        self.bounding_sphere = Some(bounding_sphere);
    }

    /// `SkinnedMesh.getVertexPosition( index, target )` — `Mesh`'s morphed
    /// position, then `applyBoneTransform()`.
    pub fn get_vertex_position(&self, index: usize) -> Vector3 {
        crate::objects::mesh::position_of(self.get_vertex_attribute("position", index))
    }

    /// `SkinnedMesh.getVertexAttribute( name, index, target )` — `Mesh`'s
    /// morphed value, then the bones for the attributes they move: `position`,
    /// and `normal` and `tangent` as directions, whose `w` stays as it is. See
    /// [`Mesh::get_vertex_attribute`] for the value's shape.
    pub fn get_vertex_attribute(&self, name: &str, index: usize) -> Option<Vector4> {
        // fetch the mesh data with morph targets applied
        let mut target = crate::objects::mesh::vertex_attribute(
            &self.mesh.geometry,
            &self.morph_target_influences.borrow(),
            name,
            index,
        )?;

        // apply skinning for relevant attributes
        match name {
            "position" => {
                let mut position = Vector3::new(target.x, target.y, target.z);
                self.apply_bone_transform(index, &mut position);
                target.set(position.x, position.y, position.z, target.w);
            }
            "normal" | "tangent" => {
                let mut direction = Vector4::new(target.x, target.y, target.z, 0.0);
                self.apply_bone_transform_vector4(index, &mut direction);
                target.set(direction.x, direction.y, direction.z, target.w);
            }
            _ => {}
        }

        Some(target)
    }

    /// `SkinnedMesh.raycast( raycaster, intersects )` — `Mesh.raycast()` over
    /// the skinned mesh's *own* bounds, which follow the bones, with a plain
    /// `ray.intersectsSphere()` test where `Mesh` checks `near` / `far`.
    ///
    /// A missing material is three's default `MeshBasicMaterial`, as for
    /// [`Mesh::raycast`](crate::objects::Mesh::raycast).
    pub fn raycast(
        &mut self,
        matrix_world: &Matrix4,
        object: &crate::core::ObjectRef,
        raycaster: &crate::core::Raycaster,
        intersects: &mut Vec<crate::core::Intersection>,
    ) {
        // Test with the bounding sphere in world space.
        if self.bounding_sphere.is_none() {
            self.compute_bounding_sphere();
        }
        let Some(mut sphere) = self.bounding_sphere else {
            return;
        };
        sphere.apply_matrix4(matrix_world);
        if !raycaster.ray.intersects_sphere(&sphere) {
            return;
        }

        // Convert the ray to the local space of the skinned mesh.
        let mut inverse_matrix = *matrix_world;
        inverse_matrix.invert();
        let mut ray = raycaster.ray;
        ray.apply_matrix4(&inverse_matrix);

        // Test with the bounding box in local space.
        if let Some(bounding_box) = &self.bounding_box {
            if !ray.intersects_box(bounding_box) {
                return;
            }
        }

        let this = &*self;
        let target = crate::objects::mesh::MeshRaycast {
            geometry: &this.mesh.geometry,
            side: this
                .mesh
                .material
                .as_ref()
                .map_or(crate::materials::Side::Front, |m| m.side),
            matrix_world: *matrix_world,
            draw_start: this.mesh.geometry.draw_range.start,
            draw_count: this.mesh.geometry.draw_range.count,
            vertex_attribute: &|name, index| this.get_vertex_attribute(name, index),
        };
        target.compute_intersections(raycaster, &ray, object, intersects);
    }
}
