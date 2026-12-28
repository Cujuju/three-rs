//! Port of `three.js/examples/jsm/utils/SceneUtils.js`.

use std::cmp::Ordering;
use std::rc::Rc;

use crate::addons::buffer_geometry_utils::merge_groups;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef, TypedArray};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Vector3;
use crate::objects::{Group, InstancedMesh, Mesh};
use crate::Error;

/// Components `BufferAttribute` has accessors for: `x`, `y`, `z` and `w`.
const MAX_ACCESSOR_COMPONENTS: usize = 4;

fn not_an_instanced_mesh() -> Error {
    Error::Addon {
        name: "SceneUtils",
        reason: "the object is not an InstancedMesh.".into(),
    }
}

/// `target.copy( source )` for a `Group`: `Object3D.copy()`, which leaves the
/// type and whatever `source`'s subclass adds behind, and appends clones of
/// `source`'s children.
fn copy_object3d(target: &ObjectRef, source: &ObjectRef) {
    {
        let mut target = target.borrow_mut();
        let source = source.borrow();
        target.name = source.name.clone();
        target.up = source.up;
        target.position = source.position;
        target.rotation = source.rotation;
        target.quaternion = source.quaternion;
        target.scale = source.scale;
        target.matrix = source.matrix;
        target.matrix_world = source.matrix_world;
        target.matrix_auto_update = source.matrix_auto_update;
        target.matrix_world_auto_update = source.matrix_world_auto_update;
        target.matrix_world_needs_update = source.matrix_world_needs_update;
        target.layers = source.layers;
        target.visible = source.visible;
        target.cast_shadow = source.cast_shadow;
        target.receive_shadow = source.receive_shadow;
        target.frustum_culled = source.frustum_culled;
        target.render_order = source.render_order;
        target.user_data = source.user_data.clone();
    }
    for child in source.children() {
        target.add(&clone_tree(&child));
    }
}

/// `object.clone()`, children included.
fn clone_tree(object: &ObjectRef) -> ObjectRef {
    let clone = object.borrow().clone().into_node();
    for child in object.children() {
        clone.add(&clone_tree(&child));
    }
    clone
}

/// `createMeshesFromInstancedMesh( instancedMesh )` — a `Group` with one mesh
/// per instance, all sharing the geometry.
///
/// As in three.js, the instance colours are not carried over. Each mesh gets
/// its own copy of the material, which the port holds by value.
///
/// # Errors
///
/// [`Error::Addon`] when `instanced_mesh` is not an `InstancedMesh`.
pub fn create_meshes_from_instanced_mesh(instanced_mesh: &ObjectRef) -> Result<ObjectRef, Error> {
    let group = Group::new();
    {
        let source = instanced_mesh.borrow();
        let source = source
            .payload
            .instanced_mesh()
            .ok_or_else(not_an_instanced_mesh)?;
        for i in 0..source.count {
            let mesh = Mesh::new(source.mesh.geometry.clone(), source.mesh.material.clone());
            {
                let mut object = mesh.borrow_mut();
                let object = &mut *object;
                object.matrix = source.matrix_at(i);
                object.matrix.decompose(
                    &mut object.position,
                    &mut object.quaternion,
                    &mut object.scale,
                );
                object.sync_rotation_from_quaternion();
            }
            group.add(&mesh);
        }
    }

    copy_object3d(&group, instanced_mesh);
    // Ensure correct world matrices of the meshes.
    group.update_matrix_world(false);

    Ok(group)
}

/// `createMeshesFromMultiMaterialMesh( mesh )` — a `Group` with one
/// single-material, non-indexed mesh per material of `mesh`.
///
/// A mesh with a single material is returned as it is, with a warning.
///
/// # Differences and quirks
///
/// three.js merges the groups of `mesh`'s own geometry in place; the port
/// works on a copy, because the geometry is shared. As in three.js, the new
/// attributes are not `normalized`, so normalized integer colours are lost.
///
/// # Panics
///
/// If a group or an index of the geometry is out of range.
pub fn create_meshes_from_multi_material_mesh(mesh: &ObjectRef) -> ObjectRef {
    let (mut geometry, materials) = {
        let object = mesh.borrow();
        let materials = object.payload.material_array();
        match object.geometry() {
            Some(geometry) if !materials.is_empty() => {
                (BufferGeometry::clone(geometry), materials.to_vec())
            }
            _ => {
                eprintln!(
                    "THREE.SceneUtils.createMeshesFromMultiMaterialMesh(): The given mesh has no \
                     multiple materials."
                );
                return mesh.clone();
            }
        }
    };

    let object = Group::new();
    copy_object3d(&object, mesh);

    // Merge groups, which also sorts them.
    merge_groups(&mut geometry);
    let Some(index) = &geometry.index else {
        return object;
    };

    // One mesh per group, its vertices copied out through the index.
    for group in &geometry.groups {
        let vertices: Vec<usize> = (group.start..group.start + group.count)
            .map(|i| index.get_x(i) as usize)
            .collect();
        let mut new_geometry = BufferGeometry::new();
        for (name, attribute) in geometry.attributes() {
            new_geometry.set_attribute(name, gather(attribute, &vertices));
        }
        let material = materials.get(group.material_index).cloned();
        object.add(&Mesh::new(Rc::new(new_geometry), material));
    }

    object
}

/// The given vertices of `attribute`, in order, in an array of the same type.
fn gather(attribute: &BufferAttribute, vertices: &[usize]) -> BufferAttribute {
    let item_size = attribute.item_size;
    let array = TypedArray::zeros(attribute.kind(), vertices.len() * item_size);
    let mut gathered = BufferAttribute::from_typed(array, item_size, false);
    for (n, &vertex) in vertices.iter().enumerate() {
        for component in 0..item_size.min(MAX_ACCESSOR_COMPONENTS) {
            gathered.set_component(n, component, attribute.get_component(vertex, component));
        }
    }
    gathered
}

/// `createMultiMaterialObject( geometry, materials )` — a `Group` with one
/// mesh per material, all over the same geometry.
pub fn create_multi_material_object(
    geometry: &Rc<BufferGeometry>,
    materials: impl IntoIterator<Item = MeshBasicNodeMaterial>,
) -> ObjectRef {
    let group = Group::new();
    for material in materials {
        group.add(&Mesh::new(geometry.clone(), material));
    }
    group
}

/// `reduceVertices( object, func, initialValue )` — folds `func` over the
/// world-space position of every vertex of every visible object under
/// `object`, itself included, with morph targets and skinning applied.
///
/// As in three.js, a skinned mesh's vertices come as
/// [`SkinnedMesh::get_vertex_position`](crate::objects::SkinnedMesh::get_vertex_position)
/// gives them, without its `matrix_world`. In the default attached bind mode
/// that is the mesh's local space once the scene has been rendered.
pub fn reduce_vertices<T>(
    object: &ObjectRef,
    mut func: impl FnMut(T, &Vector3) -> T,
    initial_value: T,
) -> T {
    let mut value = initial_value;
    object.update_world_matrix(true, true);

    for child in traverse_visible_generator(object) {
        let count = child
            .borrow()
            .geometry()
            .and_then(|geometry| geometry.position())
            .map_or(0, BufferAttribute::count);
        for i in 0..count {
            // `func` runs with the object released, so it may borrow it.
            let vertex = world_vertex(&child, i);
            value = func(value, &vertex);
        }
    }

    value
}

/// Vertex `index` of `object`, in world space unless it is skinned.
fn world_vertex(object: &ObjectRef, index: usize) -> Vector3 {
    let object = object.borrow();
    if let Some(skinned) = object.skinned_mesh() {
        // As in three.js, without `matrixWorld`.
        return skinned.get_vertex_position(index);
    }
    let mut vertex = match object.mesh() {
        Some(mesh) => mesh.get_vertex_position(index),
        None => object
            .geometry()
            .and_then(|geometry| geometry.position())
            .expect("three-rs: the caller found this object's position attribute")
            .get_vector3(index),
    };
    vertex.apply_matrix4(&object.matrix_world);
    vertex
}

/// `sortInstancedMesh( mesh, compareFn )` — reorders the instances: their
/// matrices, colours and every instanced attribute of the geometry.
///
/// `compare` takes two instance indices and is called with `mesh` released,
/// so it may read the instances. It must be a total order. Everything
/// reordered is marked for upload, which three.js leaves to the caller. As in
/// three.js, interleaved instanced attributes are not reordered.
///
/// # Errors
///
/// [`Error::Addon`] when `mesh` is not an `InstancedMesh`.
///
/// # Panics
///
/// If the mesh draws more instances than an instanced attribute holds.
pub fn sort_instanced_mesh(
    mesh: &ObjectRef,
    mut compare: impl FnMut(usize, usize) -> Ordering,
) -> Result<(), Error> {
    let count = mesh
        .borrow()
        .payload
        .instanced_mesh()
        .ok_or_else(not_an_instanced_mesh)?
        .count;

    // Compute the sort order.
    let mut tokens: Vec<usize> = (0..count).collect();
    tokens.sort_by(|&a, &b| compare(a, b));

    // Apply it.
    let mut object = mesh.borrow_mut();
    let InstancedMesh {
        mesh,
        instance_matrix,
        instance_color,
        ..
    } = object
        .payload
        .instanced_mesh_mut()
        .ok_or_else(not_an_instanced_mesh)?;
    for attribute in std::iter::once(instance_matrix).chain(instance_color) {
        let item_size = attribute.item_size;
        let source = attribute.array().to_vec();
        let array = attribute.array_mut();
        for (i, &from) in tokens.iter().enumerate() {
            array[i * item_size..][..item_size]
                .copy_from_slice(&source[from * item_size..][..item_size]);
        }
    }
    for (_, attribute) in mesh.geometry.attributes() {
        if !attribute.is_instanced() || attribute.is_interleaved() {
            continue;
        }
        let item_size = attribute.item_size;
        let source = attribute.data().clone();
        {
            let mut data = attribute.data_mut();
            for (i, &from) in tokens.iter().enumerate() {
                for component in 0..item_size.min(MAX_ACCESSOR_COMPONENTS) {
                    let value = source.get(from * item_size + component);
                    data.set(i * item_size + component, value);
                }
            }
        }
        attribute.set_needs_update();
    }

    Ok(())
}

/// `traverseGenerator( object )` — `object` and its descendants, parents
/// first, as [`ObjectRef::traverse`] visits them.
pub fn traverse_generator(object: &ObjectRef) -> impl Iterator<Item = ObjectRef> {
    Traverse::new(object, false)
}

/// `traverseVisibleGenerator( object )` — like [`traverse_generator`], but
/// skipping invisible objects and everything under them.
pub fn traverse_visible_generator(object: &ObjectRef) -> impl Iterator<Item = ObjectRef> {
    Traverse::new(object, true)
}

/// `traverseAncestorsGenerator( object )` — `object`'s parent, its parent, and
/// so on up to the root.
pub fn traverse_ancestors_generator(object: &ObjectRef) -> impl Iterator<Item = ObjectRef> {
    std::iter::successors(object.parent(), ObjectRef::parent)
}

/// A depth-first walk that reads each object's children only when it moves
/// past the object, as three.js' generators do.
struct Traverse {
    root: Option<ObjectRef>,
    /// The object last returned, whose children come next.
    last: Option<ObjectRef>,
    /// The children still to visit, one iterator per level.
    levels: Vec<std::vec::IntoIter<ObjectRef>>,
    visible_only: bool,
}

impl Traverse {
    fn new(object: &ObjectRef, visible_only: bool) -> Self {
        Self {
            root: Some(object.clone()),
            last: None,
            levels: Vec::new(),
            visible_only,
        }
    }
}

impl Iterator for Traverse {
    type Item = ObjectRef;

    fn next(&mut self) -> Option<ObjectRef> {
        if let Some(root) = self.root.take() {
            self.levels.push(vec![root].into_iter());
        }
        if let Some(last) = self.last.take() {
            self.levels.push(last.children().into_iter());
        }
        while let Some(level) = self.levels.last_mut() {
            match level.next() {
                Some(object) if self.visible_only && !object.borrow().visible => {}
                Some(object) => {
                    self.last = Some(object.clone());
                    return Some(object);
                }
                None => {
                    self.levels.pop();
                }
            }
        }
        None
    }
}
