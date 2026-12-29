//! Port of `three.js/examples/jsm/utils/SceneOptimizer.js`.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace, Matrix4};
use crate::objects::{BatchedMesh, Payload};
use crate::textures::Texture;
use crate::Error;

/// `new SceneOptimizer( scene, { debug } )` — reduces draw calls by replacing
/// meshes whose materials and attribute layouts match with one
/// [`BatchedMesh`], each mesh's colour becoming its instance colour.
///
/// # As in three.js
///
/// - Materials match on the properties three.js hashes. Others, node slots
///   such as `color_node` included, are taken from the first mesh of a batch.
/// - Geometries with equal indices and positions count as one, so meshes that
///   differ only in, say, `uv` all get the first one's.
/// - Instanced, skinned and batched meshes count as plain meshes, so keep them
///   out of the optimized tree.
/// - A batched mesh is removed with everything under it.
///
/// `toInstancingMesh()`, which only throws "not implemented yet" in three.js,
/// has no counterpart.
pub struct SceneOptimizer {
    /// `this.scene`, the root of the tree to optimize.
    pub scene: ObjectRef,
    /// `this.debug` — print the draw-call counts after optimizing.
    pub debug: bool,
}

/// One entry of `_analyzeModel()`'s `batchGroups`.
struct BatchGroup {
    /// The meshes to batch, each with its geometry's hash.
    meshes: Vec<(ObjectRef, String)>,
    /// `geometryStats`: the distinct geometries by hash.
    geometries: HashMap<String, Rc<BufferGeometry>>,
    /// `materialProps`, a clone of the first mesh's material.
    material: MeshBasicNodeMaterial,
}

fn error(reason: impl Into<String>) -> Error {
    Error::Addon {
        name: "SceneOptimizer",
        reason: reason.into(),
    }
}

impl SceneOptimizer {
    /// `new SceneOptimizer( scene )`, with `debug` off.
    pub fn new(scene: &ObjectRef) -> Self {
        Self {
            scene: scene.clone(),
            debug: false,
        }
    }

    /// `toBatchedMesh()` — batches every group of two or more matching meshes,
    /// then removes the originals and the groups left empty. Returns the scene.
    ///
    /// # Errors
    ///
    /// [`Error::Addon`], with the scene unchanged, when a mesh has an array of
    /// materials, has no `position`, reads a buffer that exists only
    /// on the GPU, or would share a batch with a mesh that differs in having
    /// an index. three.js throws in these cases.
    pub fn to_batched_mesh(&self) -> Result<ObjectRef, Error> {
        let (batch_groups, single_meshes) = self.analyze_model()?;

        let mut meshes_to_remove = Vec::new();
        for group in &batch_groups {
            create_batched_mesh(group);
            meshes_to_remove.extend(group.meshes.iter().map(|(mesh, _)| mesh));
        }
        // `disposeMeshes()`: the geometries and materials go with their owners.
        for mesh in &meshes_to_remove {
            mesh.remove_from_parent();
        }
        remove_empty_nodes(&self.scene);

        if self.debug {
            let original = meshes_to_remove.len() + single_meshes;
            let remaining = batch_groups.len() + single_meshes;
            let reduction = (1.0 - remaining as f64 / original as f64) * 100.0;
            eprintln!(
                "Scene Optimization Results\n  \
                 Original meshes: {original}\n  \
                 Batched into: {} BatchedMesh\n  \
                 Single meshes: {single_meshes} Mesh\n  \
                 Total draw calls: {remaining}\n  \
                 Reduction Ratio: {reduction:.1}% fewer draw calls",
                batch_groups.len()
            );
        }

        Ok(self.scene.clone())
    }

    /// `_analyzeModel()`: the groups worth batching, in the order their first
    /// mesh was found, and how many meshes matched no other.
    fn analyze_model(&self) -> Result<(Vec<BatchGroup>, usize), Error> {
        let mut groups: Vec<BatchGroup> = Vec::new();
        let mut group_by_key: HashMap<String, usize> = HashMap::new();
        let mut meshes = Vec::new();

        self.scene.update_matrix_world(true);
        self.scene.traverse(&mut |node| {
            if node.borrow().is_mesh() {
                meshes.push(node.clone());
            }
        });

        // What `new Mesh( geometry )` uses.
        let default_material = MeshBasicNodeMaterial::new();
        for node in meshes {
            let object = node.borrow();
            let fail = |reason: &str| error(format!("mesh \"{}\" {reason}.", object.name));
            if !object.payload.material_array().is_empty() {
                return Err(fail("has an array of materials"));
            }
            let material = object.material().unwrap_or(&default_material);
            let geometry = object
                .geometry()
                .ok_or_else(|| fail("has no geometry"))?
                .clone();
            let position = geometry
                .position()
                .ok_or_else(|| fail("has no position attribute"))?;
            if geometry
                .index
                .iter()
                .chain(geometry.attributes().map(|(_, attribute)| attribute))
                .any(BufferAttribute::is_external)
            {
                return Err(fail("reads an external GPU buffer"));
            }

            let signature = attributes_signature(&geometry);
            let geometry_hash = geometry_hash(&geometry, position, &signature);
            let key = format!("{}_{signature}", material_properties_hash(material));

            let i = *group_by_key.entry(key).or_insert_with(|| {
                groups.push(BatchGroup {
                    meshes: Vec::new(),
                    geometries: HashMap::new(),
                    material: material.clone(),
                });
                groups.len() - 1
            });
            let group = &mut groups[i];
            if let Some(other) = group.geometries.values().next() {
                if other.index.is_some() != geometry.index.is_some() {
                    return Err(fail(
                        "cannot be batched: all geometries must consistently have \"index\"",
                    ));
                }
            }
            group
                .geometries
                .entry(geometry_hash.clone())
                .or_insert(geometry);
            group.meshes.push((node.clone(), geometry_hash));
        }

        let total = groups.len();
        groups.retain(|group| group.meshes.len() > 1);
        let single_meshes = total - groups.len();
        Ok((groups, single_meshes))
    }
}

/// `_createBatchedMeshes()` for one group: the `BatchedMesh`, added beside the
/// group's first mesh.
fn create_batched_mesh(group: &BatchGroup) {
    let geometries = group.geometries.values();
    let max_vertices = geometries
        .clone()
        .filter_map(|geometry| geometry.position())
        .map(BufferAttribute::count)
        .sum();
    let max_indices = geometries
        .filter_map(|geometry| geometry.index.as_ref())
        .map(BufferAttribute::count)
        .sum();

    let mut material = group.material.clone();
    // Reset the colour to white: it is set per instance.
    let white = Color::new(1.0, 1.0, 1.0);
    material.color = white;

    let batched_mesh = BatchedMesh::new(group.meshes.len(), max_vertices, max_indices, material);
    let reference_mesh = &group.meshes[0].0;
    let name = format!("{}_batch", reference_mesh.borrow().name);

    let parent = reference_mesh.parent();
    let mut inverse_parent_matrix = Matrix4::identity();
    if let Some(parent) = &parent {
        parent.update_world_matrix(true, false);
        inverse_parent_matrix = parent.borrow().matrix_world;
        inverse_parent_matrix.invert();
    }

    {
        let mut object = batched_mesh.borrow_mut();
        object.name = name;
        let batch = object
            .payload
            .batched_mesh_mut()
            .expect("three-rs: BatchedMesh::new returned a batched mesh");

        let mut geometry_ids: HashMap<&str, usize> = HashMap::new();
        for (mesh, geometry_hash) in &group.meshes {
            let geometry_id = *geometry_ids
                .entry(geometry_hash)
                .or_insert_with(|| batch.add_geometry(&group.geometries[geometry_hash]));
            let instance_id = batch.add_instance(geometry_id);

            mesh.update_world_matrix(true, false);
            let mesh = mesh.borrow();
            let mut local_matrix = mesh.matrix_world;
            local_matrix.premultiply(&inverse_parent_matrix);
            batch.set_matrix_at(instance_id, &local_matrix);
            let color = mesh.material().map_or(white, |material| material.color);
            batch.set_color_at(instance_id, &color);
        }
    }

    if let Some(parent) = &parent {
        parent.add(&batched_mesh);
    }
}

/// `removeEmptyNodes( object )` — removes the `Group`s and plain `Object3D`s
/// under `object` that have no children, deepest first.
pub fn remove_empty_nodes(object: &ObjectRef) {
    for child in object.children() {
        remove_empty_nodes(&child);
        let is_empty = {
            let child = child.borrow();
            let is_plain =
                child.object_type == "Object3D" && matches!(child.payload, Payload::None);
            (child.is_group || is_plain) && child.children.is_empty()
        };
        if is_empty {
            object.remove(&child);
        }
    }
}

/// `_bufferToHash( buffer )`: any hash of the type and values serves, as it is
/// only compared with others from the same call.
fn buffer_hash(attribute: &BufferAttribute) -> u64 {
    let data = attribute.data();
    let mut hasher = DefaultHasher::new();
    data.kind().hash(&mut hasher);
    for i in 0..data.len() {
        data.get(i).to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

/// `_getAttributesSignature( geometry )`.
fn attributes_signature(geometry: &BufferGeometry) -> String {
    let mut signature: Vec<String> = geometry
        .attributes()
        .map(|(name, attribute)| format!("{name}_{}_{}", attribute.item_size, attribute.normalized))
        .collect();
    signature.sort();
    signature.join("|")
}

/// `_getGeometryHash( geometry )`.
fn geometry_hash(geometry: &BufferGeometry, position: &BufferAttribute, signature: &str) -> String {
    let index = match &geometry.index {
        Some(index) => buffer_hash(index).to_string(),
        None => "noIndex".into(),
    };
    format!("{index}_{}_{signature}", buffer_hash(position))
}

/// `_getMaterialPropertiesHash( material )`.
fn material_properties_hash(material: &MeshBasicNodeMaterial) -> String {
    let m = material;
    let maps = [
        &m.map,
        &m.alpha_map,
        &m.ao_map,
        &m.bump_map,
        &m.displacement_map,
        &m.emissive_map,
        &m.light_map,
        &m.metalness_map,
        &m.normal_map,
        &m.roughness_map,
    ]
    .map(|map| map.as_ref().map(texture_hash));
    // CubeTexture exposes identity but no UV transform in this port.
    let env_map = m
        .env_map
        .as_ref()
        .map(|map| map.id())
        .or_else(|| m.equirect_env_map.as_ref().map(Texture::id));
    let physical = (
        (m.transparent, m.opacity, m.alpha_test, m.alpha_to_coverage),
        (m.side, m.vertex_colors, m.visible, m.blending, m.wireframe),
        (
            m.flat_shading,
            m.premultiplied_alpha,
            m.dithering,
            m.tone_mapped,
        ),
        (m.depth_test, m.depth_write, m.metalness, m.roughness),
        (m.clearcoat, m.clearcoat_roughness),
        (m.sheen, m.sheen_roughness, m.transmission, m.thickness),
        (m.attenuation_distance, m.ior, m.reflectivity),
        (m.iridescence, m.iridescence_ior),
        m.iridescence_thickness_range,
    );
    let colors = [&m.emissive, &m.attenuation_color, &m.sheen_color]
        .map(|color| color.get_hex(ColorSpace::Srgb));

    format!("{:?}_{physical:?}_{maps:?}_{env_map:?}_{colors:?}", m.kind)
}

/// A texture's identity and transform. Its `id` stands in for the `uuid`.
fn texture_hash(texture: &Texture) -> (usize, [f64; 5]) {
    let t = texture.borrow();
    let transform = [t.offset.x, t.offset.y, t.repeat.x, t.repeat.y, t.rotation];
    (texture.id(), transform)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::CubeTexture;

    #[test]
    fn material_matching_preserves_serialized_flags() {
        let mut m = MeshBasicNodeMaterial::new();
        let original = material_properties_hash(&m);
        m.dithering = true;
        assert_ne!(original, material_properties_hash(&m));
        m.dithering = false;
        m.tone_mapped = false;
        assert_ne!(original, material_properties_hash(&m));
    }

    #[test]
    fn material_matching_tracks_every_map_and_supported_uv_transform() {
        type Slot = fn(&mut MeshBasicNodeMaterial) -> &mut Option<Texture>;
        let slots: &[Slot] = &[
            |m| &mut m.map,
            |m| &mut m.alpha_map,
            |m| &mut m.ao_map,
            |m| &mut m.bump_map,
            |m| &mut m.displacement_map,
            |m| &mut m.emissive_map,
            |m| &mut m.light_map,
            |m| &mut m.metalness_map,
            |m| &mut m.normal_map,
            |m| &mut m.roughness_map,
        ];
        let texture = Texture::new(1, 1, None);
        let mut keys = std::collections::HashSet::new();
        for slot in slots {
            let mut material = MeshBasicNodeMaterial::new();
            *slot(&mut material) = Some(texture.clone());
            let key = || material_properties_hash(&material);
            let original = key();
            assert!(keys.insert(original.clone()));
            assert_eq!(original, material_properties_hash(&material.clone()));
            for (x, y) in [(1.0, 0.0), (0.0, 1.0)] {
                texture.set_offset(x, y);
                assert_ne!(original, key());
                texture.set_offset(0.0, 0.0);
                texture.set_repeat(1.0 + x, 1.0 + y);
                assert_ne!(original, key());
                texture.set_repeat(1.0, 1.0);
            }
            texture.set_rotation(1.0);
            assert_ne!(original, key());
            texture.set_rotation(0.0);
            assert_eq!(original, key());
            *slot(&mut material) = Some(Texture::new(1, 1, None));
            assert_ne!(original, material_properties_hash(&material));
        }
        let mut material = MeshBasicNodeMaterial::new();
        material.env_map = Some(CubeTexture::new(Vec::new()));
        let original = material_properties_hash(&material);
        assert_eq!(original, material_properties_hash(&material.clone()));
        material.env_map = Some(CubeTexture::new(Vec::new()));
        assert_ne!(original, material_properties_hash(&material));
        material.env_map = None;
        material.equirect_env_map = Some(texture.clone());
        let original = material_properties_hash(&material);
        material.equirect_env_map = Some(texture.clone_texture());
        assert_ne!(original, material_properties_hash(&material));
    }
}
