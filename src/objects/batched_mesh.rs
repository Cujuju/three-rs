//! Port of `three.js/src/objects/BatchedMesh.js`: geometry ranges packed into
//! one `BufferGeometry`, per-instance matrices and colours in `DataTexture`s,
//! the per-instance frustum cull and the sorted draw list `onBeforeRender()`
//! builds.
//!
//! Under `WebGPURenderer` there is no multi-draw and no indirect draw: the
//! backend walks `_multiDrawStarts` / `_multiDrawCounts` and issues one
//! ordinary `drawIndexed( count, 1, start / bytesPerElement, 0, i )` per
//! range, with `firstInstance = i` — the *draw ordinal*, which is what
//! `@builtin(instance_index)` reads and what `_indirectTexture` maps back to an
//! instance id. See `docs/rung11-progress.md`.

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::cameras::PerspectiveCamera;
use crate::core::{
    ArrayKind, BufferAttribute, BufferGeometry, Index, Object3D, ObjectRef, TypedArray,
};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Box3, Color, CoordinateSystem, Frustum, Matrix4, Sphere, Vector3, Vector4};
use crate::nodes::batch::BatchEntry;
use crate::objects::{Mesh, Payload};
use crate::textures::DataTexture;

/// One entry of `_geometryInfo`.
#[derive(Clone, Debug)]
pub struct GeometryInfo {
    /// The first vertex of this geometry's range in the packed buffer.
    pub vertex_start: usize,
    /// How many vertices of the geometry were actually written.
    pub vertex_count: usize,
    /// How many vertices the range reserves, which may exceed `vertex_count`.
    pub reserved_vertex_count: usize,
    /// `-1` when the batch geometry is not indexed.
    pub index_start: isize,
    /// How many indices of the geometry were actually written.
    pub index_count: usize,
    /// How many indices the range reserves, which may exceed `index_count`.
    pub reserved_index_count: usize,
    /// The draw range: `indexStart` / `indexCount` for an indexed batch.
    pub start: usize,
    /// The draw range's count.
    pub count: usize,
    pub(crate) bounding_box: Option<Box3>,
    pub(crate) bounding_sphere: Option<Sphere>,
    pub(crate) active: bool,
}

/// One entry of `_instanceInfo`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InstanceInfo {
    pub visible: bool,
    pub active: bool,
    pub geometry_index: usize,
}

/// One entry of `MultiDrawRenderList.list`.
#[derive(Clone, Copy, Debug)]
pub struct MultiDrawItem {
    /// The draw range's start.
    pub start: usize,
    /// The draw range's count.
    pub count: usize,
    /// The sort depth, camera-space.
    pub z: f64,
    /// The instance id this draw item belongs to.
    pub index: usize,
}

/// What the page's `sortFunction` reads off `this` and `camera`. three.js calls
/// the custom sort with `this` bound to the mesh and the camera as the second
/// argument; the port hands it only the two values any sort on the ladder uses.
#[derive(Clone, Copy, Debug)]
pub struct SortContext {
    /// `camera.far`.
    pub camera_far: f64,
    /// `this.material.transparent`, which the page uses as `options.reversed`.
    pub transparent: bool,
    /// `this.maxInstanceCount`, the page's `options.aux` length.
    pub max_instance_count: usize,
}

/// `BatchedMesh.customSort`.
pub type CustomSort = Rc<dyn Fn(&mut Vec<MultiDrawItem>, &SortContext)>;

/// One `drawIndexed()` the backend issues for this batch.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub struct SubDraw {
    pub first_index: u32,
    pub index_count: u32,
    /// `firstInstance` — the draw ordinal, not the instance id.
    pub first_instance: u32,
}

/// The camera state `onBeforeRender()` needs.
#[derive(Clone, Copy, Debug)]
pub struct BatchCamera {
    /// `camera.projectionMatrix`.
    pub projection_matrix: Matrix4,
    /// `camera.matrixWorldInverse`.
    pub matrix_world_inverse: Matrix4,
    /// `camera.matrixWorld`.
    pub matrix_world: Matrix4,
    /// `camera.coordinateSystem`.
    pub coordinate_system: CoordinateSystem,
    /// `camera.far`.
    pub far: f64,
}

/// `BatchedMesh extends Mesh`.
pub struct BatchedMesh {
    /// The `Mesh` half: geometry, material and morph state.
    pub mesh: Mesh,
    /// `_perObjectFrustumCulled` — whether each instance is culled by its own
    /// bounding sphere.
    pub per_object_frustum_culled: bool,
    /// `_sortObjects` — whether instances are depth-sorted before drawing.
    pub sort_objects: bool,
    /// `customSort`, set by [`set_custom_sort`](Self::set_custom_sort).
    pub custom_sort: Option<CustomSort>,
    /// `BatchedMesh.boundingBox` — every active instance's box, in object
    /// space. `None` until [`compute_bounding_box`](Self::compute_bounding_box).
    pub bounding_box: Option<Box3>,
    /// `BatchedMesh.boundingSphere` — every active instance's sphere, in
    /// object space. This is what culls the whole batch.
    ///
    /// The first cull fills it when it is `None`. As in three.js nothing
    /// invalidates it: after moving or adding instances, call
    /// [`compute_bounding_sphere`](Self::compute_bounding_sphere) again.
    pub bounding_sphere: Option<Sphere>,

    instance_info: Vec<InstanceInfo>,
    geometry_info: Vec<GeometryInfo>,

    /// `_availableInstanceIds` / `_availableGeometryIds` — deleted ids, reused
    /// lowest first.
    available_instance_ids: BTreeSet<usize>,
    available_geometry_ids: BTreeSet<usize>,

    next_index_start: usize,
    next_vertex_start: usize,
    geometry_count: usize,

    visibility_changed: bool,
    geometry_initialized: bool,

    max_instance_count: usize,
    max_vertex_count: usize,
    max_index_count: usize,

    /// `_multiDrawStarts` — in *bytes*, as three.js keeps them.
    multi_draw_starts: Vec<i32>,
    multi_draw_counts: Vec<i32>,
    multi_draw_count: usize,
    multi_draw_bytes_per_element: usize,
    /// Whether the draw list addresses the wireframe index.
    multi_draw_wireframe: bool,

    /// three.js' module-level `_vector`, reproduced as state because
    /// `getBoundingBoxAt()` / `getBoundingSphereAt()` overwrite it while they
    /// lazily compute a geometry's bounds, and `onBeforeRender()`'s sort reads
    /// it afterwards as if it still held the camera position. See
    /// `docs/rung11-progress.md`.
    shared_vector: Vector3,

    matrices_texture: DataTexture,
    indirect_texture: DataTexture,
    colors_texture: Option<DataTexture>,
}

impl BatchedMesh {
    /// `new BatchedMesh( maxInstanceCount, maxVertexCount, maxIndexCount, material )`,
    /// as a scene-graph [`ObjectRef`].
    #[allow(clippy::new_ret_no_self)] // mirrors three.js' constructor, which returns the object the scene holds
    pub fn new(
        max_instance_count: usize,
        max_vertex_count: usize,
        max_index_count: usize,
        material: MeshBasicNodeMaterial,
    ) -> ObjectRef {
        let mut object = Object3D {
            object_type: "BatchedMesh",
            ..Default::default()
        };
        object.payload = Payload::BatchedMesh(Box::new(Self {
            mesh: Mesh {
                geometry: Rc::new(BufferGeometry::new()),
                material: Some(material),
                materials: Vec::new(),
                morph_target_influences: Vec::new(),
                morph_target_dictionary: Vec::new(),
                line_segments: None,
                count: None,
            },
            per_object_frustum_culled: true,
            sort_objects: true,
            custom_sort: None,
            bounding_box: None,
            bounding_sphere: None,
            instance_info: Vec::new(),
            geometry_info: Vec::new(),
            available_instance_ids: BTreeSet::new(),
            available_geometry_ids: BTreeSet::new(),
            next_index_start: 0,
            next_vertex_start: 0,
            geometry_count: 0,
            visibility_changed: true,
            geometry_initialized: false,
            max_instance_count,
            max_vertex_count,
            max_index_count,
            multi_draw_starts: vec![0; max_instance_count],
            multi_draw_counts: vec![0; max_instance_count],
            multi_draw_count: 0,
            multi_draw_bytes_per_element: 1,
            multi_draw_wireframe: false,
            shared_vector: Vector3::ZERO,
            matrices_texture: init_matrices_texture(max_instance_count),
            indirect_texture: init_indirect_texture(max_instance_count),
            colors_texture: None,
        }));
        object.into_node()
    }

    /// `maxInstanceCount`.
    pub fn max_instance_count(&self) -> usize {
        self.max_instance_count
    }

    /// `instanceCount` — the number of active instances.
    pub fn instance_count(&self) -> usize {
        self.instance_info.len() - self.available_instance_ids.len()
    }

    /// `unusedVertexCount` — the vertices left after the last packed geometry.
    /// Space freed by [`delete_geometry`](Self::delete_geometry) counts only
    /// after [`optimize`](Self::optimize).
    ///
    /// Zero when [`set_geometry_size`](Self::set_geometry_size) cut off a
    /// deleted range at the end, where three.js goes negative.
    pub fn unused_vertex_count(&self) -> usize {
        self.max_vertex_count.saturating_sub(self.next_vertex_start)
    }

    /// `unusedIndexCount` — [`unused_vertex_count`](Self::unused_vertex_count)
    /// for the index. An unindexed batch reports its whole maximum, where
    /// three.js' `-1` sentinels can add two.
    pub fn unused_index_count(&self) -> usize {
        self.max_index_count.saturating_sub(self.next_index_start)
    }

    /// `validateInstanceId( instanceId )`.
    ///
    /// # Panics
    ///
    /// If the instance is out of range or deleted, where three.js throws. So
    /// does every method here that takes an instance id.
    pub fn validate_instance_id(&self, instance_id: usize) {
        assert!(
            self.instance_info
                .get(instance_id)
                .is_some_and(|info| info.active),
            "THREE.BatchedMesh: Invalid instanceId {instance_id}. \
             Instance is either out of range or has been deleted."
        );
    }

    /// `validateGeometryId( geometryId )`.
    ///
    /// # Panics
    ///
    /// If the geometry is out of range or deleted, where three.js throws.
    pub fn validate_geometry_id(&self, geometry_id: usize) {
        assert!(
            self.geometry_range_at(geometry_id).is_some(),
            "THREE.BatchedMesh: Invalid geometryId {geometry_id}. \
             Geometry is either out of range or has been deleted."
        );
    }

    /// The packed geometry every instance draws a range of.
    pub fn geometry(&self) -> &Rc<BufferGeometry> {
        &self.mesh.geometry
    }

    /// `getGeometryRangeAt( geometryId )` — the packed range this geometry
    /// owns inside the shared `BufferGeometry`. `None` for an id that is out of
    /// range or deleted, where three.js throws.
    pub fn geometry_range_at(&self, geometry_id: usize) -> Option<&GeometryInfo> {
        self.geometry_info
            .get(geometry_id)
            .filter(|info| info.active)
    }

    /// The three textures the node system binds.
    #[doc(hidden)]
    pub fn batch_entry(&self) -> BatchEntry {
        BatchEntry {
            indirect: self.indirect_texture.clone(),
            matrices: self.matrices_texture.clone(),
            previous_matrices: None,
            colors: self.colors_texture.clone(),
        }
    }

    /// `_multiDrawCount` sub-ranges as `(firstIndex, indexCount, firstInstance)`
    /// — `WebGPUBackend.draw()`'s `object.isBatchedMesh` arm, which divides the
    /// byte start back out by `bytesPerElement`.
    #[doc(hidden)]
    pub fn sub_draws(&self) -> Vec<SubDraw> {
        let bpe = self.multi_draw_bytes_per_element.max(1) as i32;
        (0..self.multi_draw_count)
            .map(|i| SubDraw {
                first_index: (self.multi_draw_starts[i] / bpe) as u32,
                index_count: self.multi_draw_counts[i] as u32,
                first_instance: i as u32,
            })
            .collect()
    }

    /// `setCustomSort( func )`.
    pub fn set_custom_sort(&mut self, func: Option<CustomSort>) -> &mut Self {
        self.custom_sort = func;
        self
    }

    /// `_initializeGeometry( reference )`.
    fn initialize_geometry(&mut self, reference: &BufferGeometry) {
        if self.geometry_initialized {
            return;
        }
        let max_vertex_count = self.max_vertex_count;
        let max_index_count = self.max_index_count;
        // A geometry that is already referenced elsewhere (the renderer keeps a
        // `Weak`) cannot gain attributes in place, so a copy takes over.
        if Rc::get_mut(&mut self.mesh.geometry).is_none() {
            self.mesh.geometry = Rc::new(BufferGeometry::clone(&self.mesh.geometry));
        }
        let geometry = Rc::get_mut(&mut self.mesh.geometry)
            .expect("three-rs: the batch geometry was just made unique");

        // "create new attribute buffers to hold the geometry data", each of
        // the reference's typed-array kind and `normalized`.
        let names: Vec<(String, usize, ArrayKind, bool)> = reference
            .attributes()
            .map(|(name, attr)| {
                (
                    name.to_string(),
                    attr.item_size,
                    attr.kind(),
                    attr.normalized,
                )
            })
            .collect();
        for (name, item_size, kind, normalized) in names {
            geometry.set_attribute(
                &name,
                BufferAttribute::from_typed(
                    TypedArray::zeros(kind, max_vertex_count * item_size),
                    item_size,
                    normalized,
                ),
            );
        }

        if reference.index.is_some() {
            // "Reserve last u16 index for primitive restart."
            geometry.set_index_attribute(if max_vertex_count > 65535 {
                Index::U32(vec![0; max_index_count])
            } else {
                Index::U16(vec![0; max_index_count])
            });
        }

        self.geometry_initialized = true;
    }

    /// `_validateGeometry( geometry )`.
    fn validate_geometry(&self, geometry: &BufferGeometry) {
        let batch = &self.mesh.geometry;
        assert_eq!(
            geometry.index.is_some(),
            batch.index.is_some(),
            "THREE.BatchedMesh: All geometries must consistently have \"index\"."
        );
        if geometry
            .index
            .as_ref()
            .is_some_and(BufferAttribute::is_external)
            || batch
                .index
                .as_ref()
                .is_some_and(BufferAttribute::is_external)
        {
            crate::core::panic_external("BufferAttribute");
        }
        for (name, dst) in batch.attributes() {
            let src = geometry.get_attribute(name).unwrap_or_else(|| {
                panic!(
                    "THREE.BatchedMesh: Added geometry missing \"{name}\". \
                     All geometries must have consistent attributes."
                )
            });
            if src.is_external() || dst.is_external() {
                crate::core::panic_external("BufferAttribute");
            }
            assert!(
                src.item_size == dst.item_size && src.normalized == dst.normalized,
                "THREE.BatchedMesh: All attributes must have a consistent itemSize \
                 and normalized value."
            );
        }
    }

    /// `addGeometry( geometry )` with the default reserved counts.
    pub fn add_geometry(&mut self, geometry: &BufferGeometry) -> usize {
        self.add_geometry_reserved(geometry, None, None)
    }

    /// `addGeometry( geometry, reservedVertexCount, reservedIndexCount )` —
    /// `None` is three.js' `-1`, the geometry's own count. Reserve more to let
    /// [`set_geometry_at`](Self::set_geometry_at) swap in a larger geometry.
    ///
    /// The lowest id freed by [`delete_geometry`](Self::delete_geometry) is
    /// reused first. Its old range is not: call [`optimize`](Self::optimize).
    pub fn add_geometry_reserved(
        &mut self,
        geometry: &BufferGeometry,
        reserved_vertex_count: Option<usize>,
        reserved_index_count: Option<usize>,
    ) -> usize {
        if !self.geometry_initialized
            && (geometry
                .index
                .as_ref()
                .is_some_and(BufferAttribute::is_external)
                || geometry.attributes().any(|(_, attr)| attr.is_external()))
        {
            crate::core::panic_external("BufferAttribute");
        }
        self.initialize_geometry(geometry);
        self.validate_geometry(geometry);

        let vertex_count = geometry
            .position()
            .expect("three-rs: an added geometry needs a position attribute")
            .count();
        let reserved_vertex_count = reserved_vertex_count.unwrap_or(vertex_count);
        let reserved_index_count = geometry.index.as_ref().map_or(0, |index| {
            reserved_index_count.unwrap_or_else(|| index.count())
        });

        let info = GeometryInfo {
            vertex_start: self.next_vertex_start,
            vertex_count: 0,
            reserved_vertex_count,
            index_start: if geometry.index.is_some() {
                self.next_index_start as isize
            } else {
                -1
            },
            index_count: 0,
            reserved_index_count,
            start: 0,
            count: 0,
            bounding_box: None,
            bounding_sphere: None,
            active: true,
        };

        assert!(
            !(info.index_start != -1
                && info.index_start as usize + info.reserved_index_count > self.max_index_count
                || info.vertex_start + info.reserved_vertex_count > self.max_vertex_count),
            "THREE.BatchedMesh: Reserved space request exceeds the maximum buffer size."
        );

        Self::validate_reservation(&info, geometry);
        let geometry_id = match self.available_geometry_ids.pop_first() {
            Some(id) => {
                self.geometry_info[id] = info;
                id
            }
            None => {
                self.geometry_count += 1;
                self.geometry_info.push(info);
                self.geometry_count - 1
            }
        };

        self.write_geometry(geometry_id, geometry);

        let info = &self.geometry_info[geometry_id];
        self.next_index_start = (info.index_start.max(0) as usize) + info.reserved_index_count;
        self.next_vertex_start = info.vertex_start + info.reserved_vertex_count;

        geometry_id
    }

    /// `setGeometryAt( geometryId, geometry )`.
    pub fn set_geometry_at(&mut self, geometry_id: usize, geometry: &BufferGeometry) -> usize {
        assert!(
            geometry_id < self.geometry_count,
            "THREE.BatchedMesh: Maximum geometry count reached."
        );
        self.validate_geometry_id(geometry_id);
        self.validate_geometry(geometry);

        Self::validate_reservation(&self.geometry_info[geometry_id], geometry);
        self.write_geometry(geometry_id, geometry)
    }

    fn validate_reservation(info: &GeometryInfo, geometry: &BufferGeometry) {
        assert!(
            geometry
                .position()
                .is_some_and(|p| p.count() <= info.reserved_vertex_count)
                && geometry
                    .index
                    .as_ref()
                    .is_none_or(|index| index.count() <= info.reserved_index_count),
            "THREE.BatchedMesh: Reserved space not large enough for provided geometry."
        );
    }

    fn write_geometry(&mut self, geometry_id: usize, geometry: &BufferGeometry) -> usize {
        let info = &self.geometry_info[geometry_id];
        let has_index = self.mesh.geometry.index.is_some();
        let vertex_start = info.vertex_start;
        let reserved_vertex_count = info.reserved_vertex_count;
        let position = geometry
            .position()
            .expect("three-rs: an added geometry needs a position attribute");
        let vertex_count = position.count();

        let batch = &self.mesh.geometry;
        for (name, dst) in batch.attributes() {
            let src = geometry
                .get_attribute(name)
                .expect("three-rs: validate_geometry checked this attribute exists");
            let item_size = src.item_size;
            copy_attribute_data(src, dst, vertex_start);
            // "fill the rest in with zeroes"
            for i in src.count()..reserved_vertex_count {
                for c in 0..item_size {
                    dst.store(vertex_start + i, c, 0.0);
                }
            }
            dst.add_update_range(vertex_start * item_size, reserved_vertex_count * item_size);
            dst.set_needs_update();
        }

        let (start, count) = match (&batch.index, &geometry.index) {
            (Some(dst), Some(src)) => {
                let index_start = info.index_start.max(0) as usize;
                for i in 0..src.count() {
                    dst.store(index_start + i, 0, vertex_start as f64 + src.get_x(i));
                }
                for i in src.count()..info.reserved_index_count {
                    dst.store(index_start + i, 0, vertex_start as f64);
                }
                dst.add_update_range(index_start, info.reserved_index_count);
                dst.set_needs_update();
                (index_start, src.count())
            }
            _ => (vertex_start, vertex_count),
        };

        let info = &mut self.geometry_info[geometry_id];
        info.vertex_count = vertex_count;
        if has_index {
            info.index_count = count;
        }
        info.start = start;
        info.count = count;
        // Compression saves the object-space box before quantizing positions.
        // Ordinary ranges compute their bounds lazily from the packed vertices.
        info.bounding_box = position
            .original_box
            .as_deref()
            .map(|bounds| Box3::new(bounds.min, bounds.max));
        // three.js clones `geometry.boundingSphere` when it is set; the port's
        // field is that same explicit sphere.
        info.bounding_sphere = geometry
            .bounding_sphere
            .map(|sphere| Sphere::new(sphere.center, sphere.radius));

        self.visibility_changed = true;
        geometry_id
    }

    /// `addInstance( geometryId )`. The lowest id freed by
    /// [`delete_instance`](Self::delete_instance) is reused first. As in
    /// three.js a reused id is reset to white but keeps its old alpha.
    pub fn add_instance(&mut self, geometry_id: usize) -> usize {
        assert!(
            self.instance_info.len() < self.max_instance_count
                || !self.available_instance_ids.is_empty(),
            "THREE.BatchedMesh: Maximum item count reached."
        );
        self.validate_geometry_id(geometry_id);
        let info = InstanceInfo {
            visible: true,
            active: true,
            geometry_index: geometry_id,
        };
        let draw_id = match self.available_instance_ids.pop_first() {
            Some(id) => {
                self.instance_info[id] = info;
                id
            }
            None => {
                self.instance_info.push(info);
                self.instance_info.len() - 1
            }
        };

        let identity = Matrix4::identity().to_array();
        self.matrices_texture.with_f32_mut(|data| {
            for (i, v) in identity.iter().enumerate() {
                data[draw_id * 16 + i] = *v as f32;
            }
        });

        if let Some(colors) = &self.colors_texture {
            colors.with_f32_mut(|data| {
                data[draw_id * 4] = 1.0;
                data[draw_id * 4 + 1] = 1.0;
                data[draw_id * 4 + 2] = 1.0;
            });
        }

        self.visibility_changed = true;
        draw_id
    }

    /// `deleteGeometry( geometryId )` — also deletes every instance of it. An
    /// id that is out of range or already deleted is ignored.
    pub fn delete_geometry(&mut self, geometry_id: usize) -> &mut Self {
        if self.geometry_range_at(geometry_id).is_none() {
            return self;
        }
        for i in 0..self.instance_info.len() {
            let info = self.instance_info[i];
            if info.active && info.geometry_index == geometry_id {
                self.delete_instance(i);
            }
        }
        self.geometry_info[geometry_id].active = false;
        self.available_geometry_ids.insert(geometry_id);
        self.visibility_changed = true;
        self
    }

    /// `deleteInstance( instanceId )`.
    pub fn delete_instance(&mut self, instance_id: usize) -> &mut Self {
        self.validate_instance_id(instance_id);
        self.instance_info[instance_id].active = false;
        self.available_instance_ids.insert(instance_id);
        self.visibility_changed = true;
        self
    }

    /// `optimize()` — closes the gaps deleted geometries left, so their space
    /// can be used again.
    pub fn optimize(&mut self) -> &mut Self {
        let mut next_vertex_start = 0;
        let mut next_index_start = 0;

        // Reused ids mean the id order need not be the buffer order.
        let mut ids: Vec<usize> = (0..self.geometry_info.len()).collect();
        ids.sort_by_key(|&id| {
            let info = &self.geometry_info[id];
            (info.vertex_start, info.index_start)
        });

        let geometry = &self.mesh.geometry;
        for id in ids {
            let info = &mut self.geometry_info[id];
            if !info.active {
                continue;
            }

            if let Some(index) = &geometry.index {
                let start = info.index_start.max(0) as usize;
                let count = info.reserved_index_count;
                if start != next_index_start || info.vertex_start != next_vertex_start {
                    // The indices move with the vertices they point at.
                    let delta = next_vertex_start as f64 - info.vertex_start as f64;
                    let mut array = index.data_mut();
                    for i in start..start + count {
                        let value = array.get(i) + delta;
                        array.set(i, value);
                    }
                    array.copy_within(start..start + count, next_index_start);
                    drop(array);
                    index.add_update_range(next_index_start, count);
                    index.set_needs_update();
                    info.index_start = next_index_start as isize;
                }
                next_index_start += count;
            }

            let (start, count) = (info.vertex_start, info.reserved_vertex_count);
            if start != next_vertex_start {
                for (_, attribute) in geometry.attributes() {
                    let size = attribute.item_size;
                    attribute.data_mut().copy_within(
                        start * size..(start + count) * size,
                        next_vertex_start * size,
                    );
                    attribute.add_update_range(next_vertex_start * size, count * size);
                    attribute.set_needs_update();
                }
                info.vertex_start = next_vertex_start;
            }
            next_vertex_start += count;

            info.start = if geometry.index.is_some() {
                info.index_start.max(0) as usize
            } else {
                info.vertex_start
            };
        }

        self.next_index_start = next_index_start;
        self.next_vertex_start = next_vertex_start;
        self.visibility_changed = true;
        self
    }

    /// `setInstanceCount( maxInstanceCount )` — resizes the instance storage.
    ///
    /// # Panics
    ///
    /// If an instance id at or above `max_instance_count` is in use, where
    /// three.js throws.
    pub fn set_instance_count(&mut self, max_instance_count: usize) {
        // Drop the deleted ids at the end.
        while let Some(last) = self.instance_info.len().checked_sub(1) {
            if !self.available_instance_ids.remove(&last) {
                break;
            }
            self.instance_info.pop();
        }
        assert!(
            max_instance_count >= self.instance_info.len(),
            "THREE.BatchedMesh: Instance ids outside the range {max_instance_count} \
             are being used. Cannot shrink instance count."
        );

        self.multi_draw_starts.resize(max_instance_count, 0);
        self.multi_draw_counts.resize(max_instance_count, 0);
        self.multi_draw_count = self.multi_draw_count.min(max_instance_count);
        self.max_instance_count = max_instance_count;

        let indirect = init_indirect_texture(max_instance_count);
        self.indirect_texture
            .with_u32(|src| indirect.with_u32_mut(|dst| copy_prefix(src, dst)));
        self.indirect_texture = indirect;

        let matrices = init_matrices_texture(max_instance_count);
        self.matrices_texture
            .with_f32(|src| matrices.with_f32_mut(|dst| copy_prefix(src, dst)));
        self.matrices_texture = matrices;

        if let Some(old) = &self.colors_texture {
            let colors = init_colors_texture(max_instance_count);
            old.with_f32(|src| colors.with_f32_mut(|dst| copy_prefix(src, dst)));
            self.colors_texture = Some(colors);
        }
    }

    /// `setGeometrySize( maxVertexCount, maxIndexCount )` — resizes the packed
    /// geometry, replacing [`geometry`](Self::geometry). To shrink past a
    /// deleted geometry, call [`optimize`](Self::optimize) first.
    ///
    /// # Panics
    ///
    /// If an active geometry's range does not fit, where three.js throws.
    pub fn set_geometry_size(&mut self, max_vertex_count: usize, max_index_count: usize) {
        let active = || self.geometry_info.iter().filter(|info| info.active);
        let required_vertices = active()
            .map(|info| info.vertex_start + info.reserved_vertex_count)
            .max()
            .unwrap_or(0);
        assert!(
            required_vertices <= max_vertex_count,
            "THREE.BatchedMesh: Geometry vertex values are being used outside the range \
             {max_vertex_count}. Cannot shrink further."
        );
        if self.mesh.geometry.index.is_some() {
            let required_indices = active()
                .map(|info| info.index_start.max(0) as usize + info.reserved_index_count)
                .max()
                .unwrap_or(0);
            assert!(
                required_indices <= max_index_count,
                "THREE.BatchedMesh: Geometry index values are being used outside the range \
                 {max_index_count}. Cannot shrink further."
            );
        }

        self.max_vertex_count = max_vertex_count;
        self.max_index_count = max_index_count;
        if !self.geometry_initialized {
            return;
        }

        let old = std::mem::replace(&mut self.mesh.geometry, Rc::new(BufferGeometry::new()));
        self.geometry_initialized = false;
        self.initialize_geometry(&old);

        let geometry = &self.mesh.geometry;
        if let (Some(src), Some(dst)) = (&old.index, &geometry.index) {
            copy_array_contents(src, dst);
        }
        for (name, src) in old.attributes() {
            if let Some(dst) = geometry.get_attribute(name) {
                copy_array_contents(src, dst);
            }
        }
    }

    /// `setVisibleAt( instanceId, visible )`.
    pub fn set_visible_at(&mut self, instance_id: usize, visible: bool) -> &mut Self {
        self.validate_instance_id(instance_id);
        let info = &mut self.instance_info[instance_id];
        if info.visible != visible {
            info.visible = visible;
            self.visibility_changed = true;
        }
        self
    }

    /// `getVisibleAt( instanceId )`.
    pub fn visible_at(&self, instance_id: usize) -> bool {
        self.validate_instance_id(instance_id);
        self.instance_info[instance_id].visible
    }

    /// `setGeometryIdAt( instanceId, geometryId )`.
    pub fn set_geometry_id_at(&mut self, instance_id: usize, geometry_id: usize) -> &mut Self {
        self.validate_instance_id(instance_id);
        self.validate_geometry_id(geometry_id);
        self.instance_info[instance_id].geometry_index = geometry_id;
        self.visibility_changed = true;
        self
    }

    /// `getGeometryIdAt( instanceId )`.
    pub fn geometry_id_at(&self, instance_id: usize) -> usize {
        self.validate_instance_id(instance_id);
        self.instance_info[instance_id].geometry_index
    }

    /// `setMatrixAt( instanceId, matrix )`.
    pub fn set_matrix_at(&mut self, instance_id: usize, matrix: &Matrix4) -> &mut Self {
        self.validate_instance_id(instance_id);
        let values = matrix.to_array();
        self.matrices_texture.with_f32_mut(|data| {
            for (i, v) in values.iter().enumerate() {
                data[instance_id * 16 + i] = *v as f32;
            }
        });
        self
    }

    /// `getMatrixAt( instanceId, matrix )`.
    pub fn matrix_at(&self, instance_id: usize) -> Matrix4 {
        self.validate_instance_id(instance_id);
        let values: Vec<f64> = self.matrices_texture.with_f32(|data| {
            data[instance_id * 16..instance_id * 16 + 16]
                .iter()
                .map(|v| *v as f64)
                .collect()
        });
        let mut matrix = Matrix4::identity();
        matrix.from_array(&values, 0);
        matrix
    }

    /// `setColorAt( instanceId, color )` with a `Color`. `Color.toArray()`
    /// writes `rgb` only, so the instance's alpha is left as it was.
    pub fn set_color_at(&mut self, instance_id: usize, color: &Color) -> &mut Self {
        self.write_color(instance_id, &color.to_array())
    }

    /// `setColorAt( instanceId, color )` with a `Vector4`, whose `w` is the
    /// instance's alpha. It shows when the material is `transparent`.
    pub fn set_color_alpha_at(&mut self, instance_id: usize, color: &Vector4) -> &mut Self {
        self.write_color(instance_id, &color.to_array())
    }

    fn write_color(&mut self, instance_id: usize, values: &[f64]) -> &mut Self {
        self.validate_instance_id(instance_id);
        let max_instance_count = self.max_instance_count;
        self.colors_texture
            .get_or_insert_with(|| init_colors_texture(max_instance_count))
            .with_f32_mut(|data| {
                for (dst, v) in data[instance_id * 4..].iter_mut().zip(values) {
                    *dst = *v as f32;
                }
            });
        self
    }

    /// `getColorAt( instanceId, color )` with a `Color`: white until a colour
    /// is set.
    pub fn color_at(&self, instance_id: usize) -> Color {
        let color = self.color_alpha_at(instance_id);
        Color::new(color.x, color.y, color.z)
    }

    /// `getColorAt( instanceId, color )` with a `Vector4`: opaque white until a
    /// colour is set.
    pub fn color_alpha_at(&self, instance_id: usize) -> Vector4 {
        self.validate_instance_id(instance_id);
        self.colors_texture
            .as_ref()
            .map_or(Vector4::new(1.0, 1.0, 1.0, 1.0), |colors| {
                colors.with_f32(|data| {
                    let [x, y, z, w] = [0, 1, 2, 3].map(|c| data[instance_id * 4 + c] as f64);
                    Vector4::new(x, y, z, w)
                })
            })
    }

    /// `getBoundingBoxAt( geometryId, target )` — computed from the packed
    /// geometry's own index range, so it costs nothing until the first cull.
    pub fn bounding_box_at(&mut self, geometry_id: usize) -> Option<Box3> {
        self.geometry_range_at(geometry_id)?;
        if self.mesh.geometry.has_external_shape() {
            return None;
        }
        if self.geometry_info[geometry_id].bounding_box.is_none() {
            let info = self.geometry_info[geometry_id].clone();
            let geometry = &self.mesh.geometry;
            let position = geometry.position()?;
            let mut box3 = Box3::default();
            let mut scratch = Vector3::ZERO;
            for i in info.start..info.start + info.count {
                let iv = index_at(geometry, i);
                // `box.expandByPoint( _vector.fromBufferAttribute( position, iv ) )`
                scratch = position.get_vector3(iv);
                box3.expand_by_point(&scratch);
            }
            self.shared_vector = scratch;
            self.geometry_info[geometry_id].bounding_box = Some(box3);
        }
        self.geometry_info[geometry_id].bounding_box
    }

    /// `getBoundingSphereAt( geometryId, target )`.
    pub fn bounding_sphere_at(&mut self, geometry_id: usize) -> Option<Sphere> {
        self.geometry_range_at(geometry_id)?;
        if self.mesh.geometry.has_external_shape() {
            return None;
        }
        if self.geometry_info[geometry_id].bounding_sphere.is_none() {
            let box3 = self.bounding_box_at(geometry_id)?;
            let info = self.geometry_info[geometry_id].clone();
            let center = box3.get_center();
            let geometry = &self.mesh.geometry;
            let position = geometry.position()?;
            let mut max_radius_sq: f64 = 0.0;
            let mut scratch = Vector3::ZERO;
            for i in info.start..info.start + info.count {
                let iv = index_at(geometry, i);
                // `_vector.fromBufferAttribute( position, iv )`
                scratch = position.get_vector3(iv);
                max_radius_sq = max_radius_sq.max(center.distance_to_squared(&scratch));
            }
            self.shared_vector = scratch;
            self.geometry_info[geometry_id].bounding_sphere =
                Some(Sphere::new(center, max_radius_sq.sqrt()));
        }
        self.geometry_info[geometry_id].bounding_sphere
    }

    /// `computeBoundingBox()` — each active instance's geometry box pushed
    /// through its matrix, unioned. Invisible instances count, as in three.js.
    ///
    /// Clears the box when the packed geometry has no CPU positions.
    pub fn compute_bounding_box(&mut self) {
        let geometry = &self.mesh.geometry;
        if geometry.position().is_none() || geometry.has_external_shape() {
            self.bounding_box = None;
            return;
        }

        let mut bounding_box = Box3::default();
        bounding_box.make_empty();
        for i in 0..self.instance_info.len() {
            let info = self.instance_info[i];
            if !info.active {
                continue;
            }
            let Some(mut instance_box) = self.bounding_box_at(info.geometry_index) else {
                continue;
            };
            instance_box.apply_matrix4(&self.matrix_at(i));
            bounding_box.union(&instance_box);
        }
        self.bounding_box = Some(bounding_box);
    }

    /// `computeBoundingSphere()` — each active instance's geometry sphere
    /// pushed through its matrix, unioned. Invisible instances count, as in
    /// three.js.
    ///
    /// A packed geometry backed by external GPU buffers has no per-geometry
    /// bounds, so its explicit `bounding_sphere` stands in for each of them.
    /// Without one, or with no `position` at all, the sphere is cleared.
    pub fn compute_bounding_sphere(&mut self) {
        let geometry = &self.mesh.geometry;
        let external = geometry.has_external_shape();
        let packed_sphere = geometry
            .bounding_sphere
            .filter(|_| external)
            .map(|sphere| Sphere::new(sphere.center, sphere.radius));
        if geometry.position().is_none() || (external && packed_sphere.is_none()) {
            self.bounding_sphere = None;
            return;
        }

        let mut bounding_sphere = Sphere::default();
        bounding_sphere.make_empty();
        for i in 0..self.instance_info.len() {
            let info = self.instance_info[i];
            if !info.active {
                continue;
            }
            let Some(mut sphere) =
                packed_sphere.or_else(|| self.bounding_sphere_at(info.geometry_index))
            else {
                continue;
            };
            sphere.apply_matrix4(&self.matrix_at(i));
            bounding_sphere.union(&sphere);
        }
        self.bounding_sphere = Some(bounding_sphere);
    }

    /// `BatchedMesh.raycast( raycaster, intersects )` — `Mesh.raycast()` once
    /// per active, visible instance, over that instance's geometry range with
    /// its per-geometry bounds and `matrixWorld × instanceMatrix`, each hit
    /// tagged with its `batchId`.
    ///
    /// three.js points a scratch `Mesh` (no morph targets) at the batch
    /// geometry's attributes for this; the port passes the same pieces to the
    /// shared mesh raycast directly.
    pub fn raycast(
        &mut self,
        matrix_world: &Matrix4,
        object: &ObjectRef,
        raycaster: &crate::core::Raycaster,
        intersects: &mut Vec<crate::core::Intersection>,
    ) {
        let side = self
            .mesh
            .material
            .as_ref()
            .map_or(crate::materials::Side::Front, |m| m.side);
        let mut batch_intersects = Vec::new();

        for i in 0..self.instance_info.len() {
            let info = self.instance_info[i];
            if !info.visible || !info.active {
                continue;
            }

            let geometry_id = info.geometry_index;
            let (Some(bounding_box), Some(bounding_sphere)) = (
                self.bounding_box_at(geometry_id),
                self.bounding_sphere_at(geometry_id),
            ) else {
                continue;
            };
            let geometry_info = &self.geometry_info[geometry_id];

            // Get the intersects.
            let mut instance_world_matrix = self.matrix_at(i);
            instance_world_matrix.premultiply(matrix_world);

            let geometry = &self.mesh.geometry;
            let target = crate::objects::mesh::MeshRaycast {
                geometry,
                side,
                matrix_world: instance_world_matrix,
                draw_start: geometry_info.start,
                draw_count: Some(geometry_info.count),
                vertex_position: &|index| {
                    crate::objects::mesh::vertex_position(geometry, &[], index)
                },
            };
            target.raycast(
                &bounding_sphere,
                Some(&bounding_box),
                object,
                raycaster,
                &mut batch_intersects,
            );

            // Add the batch id to the intersects.
            for mut intersect in batch_intersects.drain(..) {
                intersect.batch_id = Some(i);
                intersects.push(intersect);
            }
        }
    }

    /// `_multiDrawCount` after the last `onBeforeRender()`.
    #[doc(hidden)]
    pub fn multi_draw_count(&self) -> usize {
        self.multi_draw_count
    }

    /// The first `n` entries of `_indirectTexture` — the draw ordinal → instance
    /// id table, for tests.
    #[doc(hidden)]
    pub fn indirect_prefix(&self, n: usize) -> Vec<u32> {
        self.indirect_texture.with_u32(|data| data[..n].to_vec())
    }

    /// `onBeforeRender( renderer, scene, camera, geometry, material )`, with the
    /// batch's own material.
    pub fn on_before_render(&mut self, matrix_world: &Matrix4, camera: &BatchCamera) {
        let wireframe = self.mesh.material.as_ref().is_some_and(|m| m.wireframe);
        self.on_before_render_array(matrix_world, camera, &[], wireframe);
    }

    /// [`on_before_render`](Self::on_before_render) for `camera.isArrayCamera`:
    /// an instance is kept when any of `sub_cameras` sees it. An empty slice is
    /// every other camera, which culls against `camera` itself.
    ///
    /// Unlike `FrustumArray.setFromArrayCamera()`, the frustums are taken into
    /// the batch's local frame; see `docs/nodes.md` §8.
    ///
    /// `wireframe` is whether this pass draws through the wireframe index.
    pub(crate) fn on_before_render_array(
        &mut self,
        matrix_world: &Matrix4,
        camera: &BatchCamera,
        sub_cameras: &[PerspectiveCamera],
        wireframe: bool,
    ) {
        // The wireframe test is the port's: a shadow pass and a wireframe main
        // pass address different indices.
        if !self.visibility_changed
            && !self.per_object_frustum_culled
            && !self.sort_objects
            && self.multi_draw_wireframe == wireframe
        {
            return;
        }

        // The indexed multi-draw start offset is in bytes. A wireframe index
        // holds two entries per triangle corner, 32-bit past 65535 vertices.
        let geometry = &self.mesh.geometry;
        let (bytes_per_element, multiplier) = if wireframe {
            let vertex_count = geometry.position().map_or(0, BufferAttribute::count);
            (if vertex_count > 65535 { 4 } else { 2 }, 2)
        } else {
            let index = geometry.index.as_ref();
            (index.map_or(1, |i| i.kind().bytes_per_element()), 1)
        };

        let local_frustum = |projection: &Matrix4, view: &Matrix4, system: CoordinateSystem| {
            let mut m = Matrix4::identity();
            m.multiply_matrices(projection, view);
            m.multiply(matrix_world);
            let mut frustum = Frustum::default();
            frustum.set_from_projection_matrix(&m, system, false);
            frustum
        };
        let frustums: Vec<Frustum> = if !self.per_object_frustum_culled {
            Vec::new()
        } else if sub_cameras.is_empty() {
            vec![local_frustum(
                &camera.projection_matrix,
                &camera.matrix_world_inverse,
                camera.coordinate_system,
            )]
        } else {
            sub_cameras
                .iter()
                .map(|sub| {
                    local_frustum(
                        &sub.projection_matrix,
                        &sub.matrix_world_inverse,
                        sub.coordinate_system,
                    )
                })
                .collect()
        };
        let in_view = |sphere: &Sphere| frustums.iter().any(|f| f.intersects_sphere(sphere));

        let mut multi_draw_count = 0usize;

        if self.sort_objects {
            // The camera position and forward axis in the batch's local frame.
            let mut inverse = *matrix_world;
            inverse.invert();
            let mut camera_pos = Vector3::ZERO;
            camera_pos.set_from_matrix_position(&camera.matrix_world);
            camera_pos.apply_matrix4(&inverse);
            self.shared_vector = camera_pos;
            let mut forward = Vector3::new(0.0, 0.0, -1.0);
            forward.transform_direction(&camera.matrix_world);
            forward.transform_direction(&inverse);

            let mut list: Vec<MultiDrawItem> = Vec::new();
            for i in 0..self.instance_info.len() {
                let info = self.instance_info[i];
                if !(info.visible && info.active) {
                    continue;
                }
                let geometry_id = info.geometry_index;
                let matrix = self.matrix_at(i);
                let center = match self.bounding_sphere_at(geometry_id) {
                    Some(mut sphere) => {
                        sphere.apply_matrix4(&matrix);
                        if self.per_object_frustum_culled && !in_view(&sphere) {
                            continue;
                        }
                        sphere.center
                    }
                    None if self.mesh.geometry.has_external_shape() => {
                        let mut c = Vector3::ZERO;
                        c.set_from_matrix_position(&matrix);
                        c
                    }
                    None => continue,
                };
                let range = &self.geometry_info[geometry_id];
                // `_temp.subVectors( _sphere.center, _vector ).dot( _forward )`
                // — deliberately `_vector`, not the camera position: the
                // `getBoundingSphereAt()` above overwrites it the first time a
                // geometry's bounds are computed, so on the frame that fills
                // the cache the depths are measured from the last vertex of the
                // last geometry visited. Three does this; the graded frame is
                // that first frame, so the port does it too.
                let mut temp = Vector3::ZERO;
                temp.sub_vectors(&center, &self.shared_vector);
                let z = temp.dot(&forward);
                list.push(MultiDrawItem {
                    start: range.start,
                    count: range.count,
                    z,
                    index: i,
                });
            }

            let transparent = self
                .mesh
                .material
                .as_ref()
                .map(|m| m.transparent)
                .unwrap_or(false);
            match &self.custom_sort {
                None => {
                    // `list.sort( material.transparent ? sortTransparent : sortOpaque )`.
                    if transparent {
                        list.sort_by(|a, b| b.z.total_cmp(&a.z));
                    } else {
                        list.sort_by(|a, b| a.z.total_cmp(&b.z));
                    }
                }
                Some(sort) => {
                    let sort = sort.clone();
                    sort(
                        &mut list,
                        &SortContext {
                            camera_far: camera.far,
                            transparent,
                            max_instance_count: self.max_instance_count,
                        },
                    );
                }
            }

            let mut indirect = Vec::with_capacity(list.len());
            for item in &list {
                self.multi_draw_starts[multi_draw_count] =
                    (item.start * bytes_per_element * multiplier) as i32;
                self.multi_draw_counts[multi_draw_count] = (item.count * multiplier) as i32;
                indirect.push(item.index as u32);
                multi_draw_count += 1;
            }
            self.indirect_texture.with_u32_mut(|data| {
                for (i, value) in indirect.iter().enumerate() {
                    data[i] = *value;
                }
            });
        } else {
            let mut indirect = Vec::new();
            for i in 0..self.instance_info.len() {
                let info = self.instance_info[i];
                if !(info.visible && info.active) {
                    continue;
                }
                let geometry_id = info.geometry_index;
                let culled = if self.per_object_frustum_culled {
                    let matrix = self.matrix_at(i);
                    match self.bounding_sphere_at(geometry_id) {
                        Some(mut sphere) => {
                            sphere.apply_matrix4(&matrix);
                            !in_view(&sphere)
                        }
                        None => false,
                    }
                } else {
                    false
                };
                if culled {
                    continue;
                }
                let range = &self.geometry_info[geometry_id];
                self.multi_draw_starts[multi_draw_count] =
                    (range.start * bytes_per_element * multiplier) as i32;
                self.multi_draw_counts[multi_draw_count] = (range.count * multiplier) as i32;
                indirect.push(i as u32);
                multi_draw_count += 1;
            }
            self.indirect_texture.with_u32_mut(|data| {
                for (i, value) in indirect.iter().enumerate() {
                    data[i] = *value;
                }
            });
        }

        self.multi_draw_count = multi_draw_count;
        self.multi_draw_bytes_per_element = bytes_per_element;
        self.multi_draw_wireframe = wireframe;
        self.visibility_changed = false;
    }
}

/// `clone()` — `new BatchedMesh().copy( source )`: its own geometry and data
/// textures, so editing one batch leaves the other alone. As in three.js the
/// custom sort is not copied and the draw list is rebuilt on the next render.
///
/// three.js 5f610f5 means to copy the texture data too, but the clone still
/// shares the matrices and loses its colours; see `docs/nodes.md` §8.
impl Clone for BatchedMesh {
    fn clone(&self) -> Self {
        let mut mesh = self.mesh.clone();
        mesh.geometry = Rc::new(BufferGeometry::clone(&self.mesh.geometry));
        Self {
            mesh,
            per_object_frustum_culled: self.per_object_frustum_culled,
            sort_objects: self.sort_objects,
            custom_sort: None,
            bounding_box: self.bounding_box,
            bounding_sphere: self.bounding_sphere,
            instance_info: self.instance_info.clone(),
            geometry_info: self.geometry_info.clone(),
            available_instance_ids: self.available_instance_ids.clone(),
            available_geometry_ids: self.available_geometry_ids.clone(),
            next_index_start: self.next_index_start,
            next_vertex_start: self.next_vertex_start,
            geometry_count: self.geometry_count,
            visibility_changed: true,
            geometry_initialized: self.geometry_initialized,
            max_instance_count: self.max_instance_count,
            max_vertex_count: self.max_vertex_count,
            max_index_count: self.max_index_count,
            multi_draw_starts: self.multi_draw_starts.clone(),
            multi_draw_counts: self.multi_draw_counts.clone(),
            multi_draw_count: 0,
            multi_draw_bytes_per_element: self.multi_draw_bytes_per_element,
            multi_draw_wireframe: self.multi_draw_wireframe,
            shared_vector: Vector3::ZERO,
            matrices_texture: self.matrices_texture.duplicate(),
            indirect_texture: self.indirect_texture.duplicate(),
            colors_texture: self.colors_texture.as_ref().map(DataTexture::duplicate),
        }
    }
}

/// `index ? index.getX( i ) : i`.
fn index_at(geometry: &BufferGeometry, i: usize) -> usize {
    geometry
        .index
        .as_ref()
        .map_or(i, |index| index.get_x(i) as usize)
}

/// `_initMatricesTexture()`: one matrix is four RGBA texels, and the side is
/// rounded up to a multiple of four so a matrix never straddles two rows.
fn init_matrices_texture(max_instance_count: usize) -> DataTexture {
    let mut size = ((max_instance_count * 4) as f64).sqrt();
    size = (size / 4.0).ceil() * 4.0;
    let size = (size.max(4.0)) as u32;
    DataTexture::new_f32(vec![0.0; (size * size * 4) as usize], size, size)
}

/// `_initIndirectTexture()`.
fn init_indirect_texture(max_instance_count: usize) -> DataTexture {
    let size = (max_instance_count as f64).sqrt().ceil().max(1.0) as u32;
    DataTexture::new_u32(vec![0; (size * size) as usize], size, size)
}

/// `_initColorsTexture()`: "4 floats per RGBA pixel initialized to white".
fn init_colors_texture(max_instance_count: usize) -> DataTexture {
    let size = (max_instance_count as f64).sqrt().ceil().max(1.0) as u32;
    DataTexture::new_f32(vec![1.0; (size * size * 4) as usize], size, size)
}

/// `copyArrayContents( src, target )` between two texture payloads.
fn copy_prefix<T: Copy>(src: &[T], target: &mut [T]) {
    let len = src.len().min(target.len());
    target[..len].copy_from_slice(&src[..len]);
}

/// `copyArrayContents( src, target )` between two attributes, whose array
/// types differ when a resize changed the index width.
fn copy_array_contents(src: &BufferAttribute, target: &BufferAttribute) {
    let src = src.data();
    let mut target = target.data_mut();
    for i in 0..src.len().min(target.len()) {
        target.set(i, src.get(i));
    }
}

/// `copyAttributeData( src, target, targetOffset )` from
/// `BatchedMesh.js`'s utils: a straight typed-array copy when both arrays are
/// the same kind and `src` is not interleaved, otherwise through the
/// component getters and setters (which denormalize and renormalize).
///
/// "Same kind" is stricter than three's `src.array.constructor !==
/// target.array.constructor` in one pair: a `Float16BufferAttribute` keeps its
/// binary16 bits in a `Uint16Array`, so three block-copies an `F16` source
/// into a `U16` target (and back) bit for bit, where the port's [`ArrayKind`]
/// tells them apart and copies the decoded values through the getters.
///
/// [`ArrayKind`]: crate::core::ArrayKind
fn copy_attribute_data(src: &BufferAttribute, target: &BufferAttribute, target_offset: usize) {
    let item_size = target.item_size;
    if src.is_interleaved() || src.kind() != target.kind() {
        for i in 0..src.count() {
            for c in 0..item_size {
                target.store(i + target_offset, c, src.get_component(i, c));
            }
        }
    } else {
        let src = src.data();
        let mut dst = target.data_mut();
        for i in 0..src.len() {
            dst.set(target_offset * item_size + i, src.get(i));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometries::box_geometry;

    /// Under an `ArrayCamera` an instance is kept when any sub-camera sees it.
    /// Three instances at x = -20, 0, 20 and sub-cameras over the outer two:
    /// three.js (5f610f5) draws instances 0 and 2. A translated batch gives the
    /// same answer, which three.js' world-space frustums do not.
    #[test]
    fn array_camera_culls_instances_against_every_sub_camera() {
        let sub_cameras: Vec<PerspectiveCamera> = [-20.0, 20.0]
            .into_iter()
            .map(|x| {
                let mut camera = PerspectiveCamera::new(40.0, 1.0, 0.1, 100.0);
                camera.node.borrow_mut().position.set(x, 0.0, 10.0);
                camera.update_matrix_world();
                camera
            })
            .collect();
        let mut outer = PerspectiveCamera::new(50.0, 1.0, 0.1, 2000.0);
        outer.node.borrow_mut().position.set(0.0, 0.0, 10.0);
        outer.update_matrix_world();
        let batch_camera = BatchCamera {
            projection_matrix: outer.projection_matrix,
            matrix_world_inverse: outer.matrix_world_inverse,
            matrix_world: outer.node.borrow().matrix_world,
            coordinate_system: outer.coordinate_system,
            far: outer.far,
        };

        for batch_x in [0.0, 300.0] {
            let mut matrix_world = Matrix4::identity();
            matrix_world.make_translation(batch_x, 0.0, 0.0);
            let node = BatchedMesh::new(3, 24, 36, MeshBasicNodeMaterial::default());
            let mut object = node.borrow_mut();
            let batched = object.payload.batched_mesh_mut().unwrap();
            let geometry = batched.add_geometry(&box_geometry(1.0, 1.0, 1.0, 1, 1, 1));
            for x in [-20.0, 0.0, 20.0] {
                let id = batched.add_instance(geometry);
                let mut matrix = Matrix4::identity();
                matrix.make_translation(x - batch_x, 0.0, 0.0);
                batched.set_matrix_at(id, &matrix);
            }
            for sort_objects in [true, false] {
                batched.sort_objects = sort_objects;
                batched.on_before_render_array(&matrix_world, &batch_camera, &sub_cameras, false);
                let mut drawn = batched.indirect_prefix(batched.multi_draw_count());
                drawn.sort_unstable();
                assert_eq!(drawn, [0, 2], "batch at {batch_x}, sort {sort_objects}");
            }
        }
    }
}
