//! Port of `three.js/src/objects/BatchedMesh.js` — the subset
//! `webgpu_mesh_batch` exercises: geometry ranges packed into one
//! `BufferGeometry`, per-instance matrices and colours in `DataTexture`s, the
//! per-instance frustum cull and the sorted draw list `_updateDrawParameters()`
//! builds.
//!
//! Under `WebGPURenderer` there is no multi-draw and no indirect draw: the
//! backend walks the merged draws and issues one ordinary `drawIndexed( count,
//! instanceCount, start / bytesPerElement, 0, firstInstance )` per *run* of
//! consecutive instances that draw the same range, with `firstInstance` the sum
//! of the instance counts before it. `@builtin(instance_index)` is therefore
//! the draw ordinal, which `_indirectTexture` maps back to an instance id. See
//! `docs/rung11-progress.md`.

use std::rc::Rc;

use crate::core::{
    ArrayKind, BufferAttribute, BufferGeometry, Index, Object3D, ObjectRef, TypedArray,
};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Box3, CoordinateSystem, Frustum, Matrix4, Sphere, Vector3};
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

/// One draw the backend issues for this batch: a run of consecutive entries of
/// the draw list that share a range, one entry of `_mergedDrawStarts` /
/// `_mergedDrawCounts` / `_mergedDrawInstanceCounts`.
///
/// three.js keeps the start in bytes, because the same arrays feed WebGL's
/// `multiDrawElements()`, and its WebGPU backend divides them back; the port
/// has the one backend and keeps the first index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub struct SubDraw {
    /// `starts[ i ] / bytesPerElement`; the first vertex of a batch with no
    /// index.
    pub first_index: u32,
    pub index_count: u32,
    /// How many instances the run merged.
    pub instance_count: u32,
    /// `firstInstance` — the draw ordinal of the run's first instance, not its
    /// instance id.
    pub first_instance: u32,
}

/// The camera state [`BatchedMesh::update_draw_parameters`] needs.
#[derive(Clone, Debug)]
pub struct BatchCamera {
    /// `camera.projectionMatrix`.
    pub projection_matrix: Matrix4,
    /// `camera.matrixWorldInverse`.
    pub matrix_world_inverse: Matrix4,
    /// `camera.matrixWorld`.
    pub matrix_world: Matrix4,
    /// `camera.coordinateSystem`.
    pub coordinate_system: CoordinateSystem,
    /// `camera.reversedDepth`.
    pub reversed_depth: bool,
    /// `camera.far`.
    pub far: f64,
    /// `camera.cameras` of an `ArrayCamera`: the `projectionMatrix *
    /// matrixWorldInverse` of each. An instance any of them sees is drawn.
    /// Empty for every other camera, which culls with its own matrices.
    pub sub_cameras: Vec<Matrix4>,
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
    /// `boundingBox` — the object's own bounds, over every active instance.
    /// `None` until [`compute_bounding_box`](Self::compute_bounding_box).
    pub bounding_box: Option<Box3>,
    /// `boundingSphere` — the object's own sphere, over every active instance,
    /// which the whole batch is culled by. The first cull computes it when it
    /// is `None`; as in three.js, moving or adding an instance does not. Call
    /// [`compute_bounding_sphere`](Self::compute_bounding_sphere) after that.
    pub bounding_sphere: Option<Sphere>,

    instance_info: Vec<InstanceInfo>,
    geometry_info: Vec<GeometryInfo>,

    next_index_start: usize,
    next_vertex_start: usize,
    geometry_count: usize,

    visibility_changed: bool,
    geometry_initialized: bool,

    max_instance_count: usize,
    max_vertex_count: usize,
    max_index_count: usize,

    /// `_multiDrawCount` — the instances in the draw list.
    multi_draw_count: usize,
    /// `_mergedDraw*` — the runs they were merged into.
    merged_draws: Vec<SubDraw>,

    matrices_texture: DataTexture,
    /// `_indirectTexture` — the table of the outermost render.
    indirect_texture: DataTexture,
    /// `_indirectTextures` — the tables of the renders nested in it, the one
    /// at call depth `n` at index `n - 1`.
    indirect_textures: Vec<Option<DataTexture>>,
    colors_texture: Option<DataTexture>,
}

/// `BatchedMesh.copy( source )`, on top of what `Mesh.copy()` does: the packed
/// geometry and the matrix, indirect and colour data are the copy's own, so
/// neither batch can write through the other. The renderer's nested indirect
/// tables are not copied; the copy makes its own when it needs them.
impl Clone for BatchedMesh {
    fn clone(&self) -> Self {
        let mut mesh = self.mesh.clone();
        mesh.geometry = Rc::new((*self.mesh.geometry).clone());
        Self {
            mesh,
            per_object_frustum_culled: self.per_object_frustum_culled,
            sort_objects: self.sort_objects,
            custom_sort: self.custom_sort.clone(),
            bounding_box: self.bounding_box,
            bounding_sphere: self.bounding_sphere,
            instance_info: self.instance_info.clone(),
            geometry_info: self.geometry_info.clone(),
            next_index_start: self.next_index_start,
            next_vertex_start: self.next_vertex_start,
            geometry_count: self.geometry_count,
            visibility_changed: true,
            geometry_initialized: self.geometry_initialized,
            max_instance_count: self.max_instance_count,
            max_vertex_count: self.max_vertex_count,
            max_index_count: self.max_index_count,
            multi_draw_count: self.multi_draw_count,
            merged_draws: self.merged_draws.clone(),
            matrices_texture: self.matrices_texture.deep_clone(),
            indirect_texture: self.indirect_texture.deep_clone(),
            indirect_textures: Vec::new(),
            colors_texture: self.colors_texture.as_ref().map(DataTexture::deep_clone),
        }
    }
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
                line_segments: None,
                count: None,
                is_sky_mesh: false,
            },
            per_object_frustum_culled: true,
            sort_objects: true,
            custom_sort: None,
            bounding_box: None,
            bounding_sphere: None,
            instance_info: Vec::new(),
            geometry_info: Vec::new(),
            next_index_start: 0,
            next_vertex_start: 0,
            geometry_count: 0,
            visibility_changed: true,
            geometry_initialized: false,
            max_instance_count,
            max_vertex_count,
            max_index_count,
            multi_draw_count: 0,
            merged_draws: Vec::new(),
            matrices_texture: init_matrices_texture(max_instance_count),
            indirect_texture: create_indirect_texture(max_instance_count),
            indirect_textures: Vec::new(),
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
        self.instance_info.iter().filter(|i| i.active).count()
    }

    /// The packed geometry every instance draws a range of.
    pub fn geometry(&self) -> &Rc<BufferGeometry> {
        &self.mesh.geometry
    }

    /// `getGeometryRangeAt( geometryId )` — the packed range this geometry
    /// owns inside the shared `BufferGeometry`.
    pub fn geometry_range_at(&self, geometry_id: usize) -> Option<&GeometryInfo> {
        self.geometry_info
            .get(geometry_id)
            .filter(|info| info.active)
    }

    /// The three textures the node system binds for a render at `call_depth`,
    /// `Batch.js`' `getIndirectTexture( batchMesh, callDepth )` choosing the
    /// indirect one.
    ///
    /// three.js swaps the texture node's value per draw; the port's texture
    /// nodes hold their texture, so a nested render builds the batch's program
    /// against its own table instead. The WGSL is the same text either way.
    #[doc(hidden)]
    pub fn batch_entry(&mut self, call_depth: u32) -> BatchEntry {
        BatchEntry {
            indirect: self.indirect_texture_for(call_depth),
            matrices: self.matrices_texture.clone(),
            colors: self.colors_texture.clone(),
        }
    }

    /// `getIndirectTexture( batchMesh, callDepth )` and `_getIndirectTexture(
    /// callDepth )`: the outermost render, at depth 0, writes
    /// `_indirectTexture`, and each nested one a table of its own, because the
    /// outer render's draws are only executed when its pass is submitted, after
    /// the nested render has written its order. With neither culling nor
    /// sorting the order is every camera's, and they share the one table.
    fn indirect_texture_for(&mut self, call_depth: u32) -> DataTexture {
        if call_depth == 0 || (!self.per_object_frustum_culled && !self.sort_objects) {
            return self.indirect_texture.clone();
        }
        let index = call_depth as usize - 1;
        if self.indirect_textures.len() <= index {
            self.indirect_textures.resize(index + 1, None);
        }
        self.indirect_textures[index]
            .get_or_insert_with(|| create_indirect_texture(self.max_instance_count))
            .clone()
    }

    /// The merged draws of the last [`update_draw_parameters`](Self::update_draw_parameters),
    /// which `WebGPUBackend.draw()`'s `object.isBatchedMesh` arm issues.
    #[doc(hidden)]
    pub fn sub_draws(&self) -> Vec<SubDraw> {
        self.merged_draws.clone()
    }

    /// `setCustomSort( func )`.
    pub fn set_custom_sort(&mut self, func: Option<CustomSort>) -> &mut Self {
        self.custom_sort = func;
        self
    }

    fn init_colors_texture(&mut self) {
        let size = (self.max_instance_count as f64).sqrt().ceil().max(1.0) as u32;
        // "4 floats per RGBA pixel initialized to white" — the alpha a
        // `Color.toArray()` never writes therefore stays 1.
        self.colors_texture = Some(DataTexture::new_f32(
            vec![1.0; (size * size * 4) as usize],
            size,
            size,
        ));
    }

    /// `_initializeGeometry( reference )`.
    fn initialize_geometry(&mut self, reference: &BufferGeometry) {
        if self.geometry_initialized {
            return;
        }
        let max_vertex_count = self.max_vertex_count;
        let max_index_count = self.max_index_count;
        let geometry = Rc::get_mut(&mut self.mesh.geometry)
            .expect("three-rs: the batch geometry is shared; add geometries before rendering");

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
        for (name, dst) in batch.attributes() {
            let src = geometry.get_attribute(name).unwrap_or_else(|| {
                panic!(
                    "THREE.BatchedMesh: Added geometry missing \"{name}\". \
                     All geometries must have consistent attributes."
                )
            });
            assert!(
                src.item_size == dst.item_size && src.normalized == dst.normalized,
                "THREE.BatchedMesh: Added geometry attribute \"{name}\" has an \
                 inconsistent itemSize or normalized value."
            );
        }
    }

    /// `addGeometry( geometry )` with the default reserved counts.
    pub fn add_geometry(&mut self, geometry: &BufferGeometry) -> usize {
        self.initialize_geometry(geometry);
        self.validate_geometry(geometry);

        let reserved_vertex_count = geometry
            .position()
            .expect("three-rs: an added geometry needs a position attribute")
            .count();
        let reserved_index_count = geometry.index.as_ref().map(|i| i.count()).unwrap_or(0);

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

        let geometry_id = self.geometry_count;
        self.geometry_count += 1;
        self.geometry_info.push(info);

        self.set_geometry_at(geometry_id, geometry);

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
        self.validate_geometry(geometry);

        let info = self.geometry_info[geometry_id].clone();
        let has_index = self.mesh.geometry.index.is_some();
        let src_index_count = geometry.index.as_ref().map(|i| i.count()).unwrap_or(0);
        assert!(
            !(has_index && src_index_count > info.reserved_index_count
                || geometry.position().map(|p| p.count()).unwrap_or(0)
                    > info.reserved_vertex_count),
            "THREE.BatchedMesh: Reserved space not large enough for provided geometry."
        );

        let vertex_start = info.vertex_start;
        let reserved_vertex_count = info.reserved_vertex_count;
        let vertex_count = geometry
            .position()
            .expect("three-rs: an added geometry needs a position attribute")
            .count();

        {
            let batch = Rc::get_mut(&mut self.mesh.geometry)
                .expect("three-rs: the batch geometry is shared; add geometries before rendering");

            let names: Vec<String> = batch.attributes().map(|(n, _)| n.to_string()).collect();
            for name in names {
                let src = geometry
                    .get_attribute(&name)
                    .expect("three-rs: validate_geometry checked this attribute exists");
                let item_size = src.item_size;
                let src_count = src.count();
                let dst = batch
                    .get_attribute_mut(&name)
                    .expect("three-rs: the batch geometry has this attribute");
                copy_attribute_data(src, dst, vertex_start);
                // "fill the rest in with zeroes"
                for i in src_count..reserved_vertex_count {
                    for c in 0..item_size {
                        dst.set_component(vertex_start + i, c, 0.0);
                    }
                }
                dst.set_needs_update();
            }
        }

        let (start, count) = if has_index {
            let index_start = info.index_start.max(0) as usize;
            let reserved_index_count = info.reserved_index_count;
            let src: Vec<u32> = match geometry.index.as_ref() {
                Some(Index::U16(v)) => v.iter().map(|&x| x as u32).collect(),
                Some(Index::U32(v)) => v.clone(),
                None => Vec::new(),
            };
            let batch = Rc::get_mut(&mut self.mesh.geometry)
                .expect("three-rs: the batch geometry is shared; add geometries before rendering");
            let write = |dst: &mut dyn FnMut(usize, u32)| {
                for (i, value) in src.iter().enumerate() {
                    dst(index_start + i, vertex_start as u32 + value);
                }
                for i in src.len()..reserved_index_count {
                    dst(index_start + i, vertex_start as u32);
                }
            };
            match batch.index.as_mut() {
                Some(Index::U16(v)) => write(&mut |i, x| v[i] = x as u16),
                Some(Index::U32(v)) => write(&mut |i, x| v[i] = x),
                None => {}
            }
            (index_start, src.len())
        } else {
            (vertex_start, vertex_count)
        };

        let info = &mut self.geometry_info[geometry_id];
        info.vertex_count = vertex_count;
        if has_index {
            info.index_count = count;
        }
        info.start = start;
        info.count = count;
        info.bounding_box = None;
        info.bounding_sphere = geometry
            .bounding_sphere
            .map(|sphere| Sphere::new(sphere.center, sphere.radius));

        self.visibility_changed = true;
        geometry_id
    }

    /// `addInstance( geometryId )`.
    pub fn add_instance(&mut self, geometry_id: usize) -> usize {
        assert!(
            self.instance_info.len() < self.max_instance_count,
            "THREE.BatchedMesh: Maximum item count reached."
        );
        let draw_id = self.instance_info.len();
        self.instance_info.push(InstanceInfo {
            visible: true,
            active: true,
            geometry_index: geometry_id,
        });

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

    /// `setMatrixAt( instanceId, matrix )`.
    pub fn set_matrix_at(&mut self, instance_id: usize, matrix: &Matrix4) -> &mut Self {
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

    /// `setColorAt( instanceId, color )`. `Color.toArray()` writes `rgb` only,
    /// so the alpha stays at the texture's initial 1.
    pub fn set_color_at(&mut self, instance_id: usize, color: &crate::math::Color) -> &mut Self {
        if self.colors_texture.is_none() {
            self.init_colors_texture();
        }
        let colors = self
            .colors_texture
            .as_ref()
            .expect("three-rs: the colours texture was just initialised");
        colors.with_f32_mut(|data| {
            data[instance_id * 4] = color.r as f32;
            data[instance_id * 4 + 1] = color.g as f32;
            data[instance_id * 4 + 2] = color.b as f32;
        });
        self
    }

    /// `getBoundingBoxAt( geometryId, target )` — computed from the packed
    /// geometry's own index range, so it costs nothing until the first cull.
    pub fn bounding_box_at(&mut self, geometry_id: usize) -> Option<Box3> {
        if geometry_id >= self.geometry_count {
            return None;
        }
        if self.geometry_info[geometry_id].bounding_box.is_none() {
            let info = self.geometry_info[geometry_id].clone();
            let geometry = &self.mesh.geometry;
            let position = geometry.position()?;
            let mut box3 = Box3::default();
            for i in info.start..info.start + info.count {
                let iv = index_at(geometry, i);
                box3.expand_by_point(&position.get_vector3(iv));
            }
            self.geometry_info[geometry_id].bounding_box = Some(box3);
        }
        self.geometry_info[geometry_id].bounding_box
    }

    /// `getBoundingSphereAt( geometryId, target )`.
    pub fn bounding_sphere_at(&mut self, geometry_id: usize) -> Option<Sphere> {
        if geometry_id >= self.geometry_count {
            return None;
        }
        if self.geometry_info[geometry_id].bounding_sphere.is_none() {
            let box3 = self.bounding_box_at(geometry_id)?;
            let info = self.geometry_info[geometry_id].clone();
            let center = box3.get_center();
            let geometry = &self.mesh.geometry;
            let position = geometry.position()?;
            let mut max_radius_sq: f64 = 0.0;
            for i in info.start..info.start + info.count {
                let iv = index_at(geometry, i);
                max_radius_sq =
                    max_radius_sq.max(center.distance_to_squared(&position.get_vector3(iv)));
            }
            self.geometry_info[geometry_id].bounding_sphere =
                Some(Sphere::new(center, max_radius_sq.sqrt()));
        }
        self.geometry_info[geometry_id].bounding_sphere
    }

    /// `computeBoundingBox()` — the union of every active instance's box, which
    /// [`Box3::expand_by_object`] reads. Call it again when instances change.
    pub fn compute_bounding_box(&mut self) {
        let mut bounding_box = Box3::default();
        for i in 0..self.instance_info.len() {
            let info = self.instance_info[i];
            if !info.active {
                continue;
            }
            let Some(mut box3) = self.bounding_box_at(info.geometry_index) else {
                continue;
            };
            box3.apply_matrix4(&self.matrix_at(i));
            bounding_box.union(&box3);
        }
        self.bounding_box = Some(bounding_box);
    }

    /// `computeBoundingSphere()` — the union of every active instance's sphere,
    /// invisible ones included. Call it again when instances change.
    pub fn compute_bounding_sphere(&mut self) {
        let mut bounding_sphere = Sphere::default();
        bounding_sphere.make_empty();
        for i in 0..self.instance_info.len() {
            let info = self.instance_info[i];
            if !info.active {
                continue;
            }
            let Some(mut sphere) = self.bounding_sphere_at(info.geometry_index) else {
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
                vertex_attribute: &|name, index| {
                    crate::objects::mesh::vertex_attribute(geometry, &[], name, index)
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

    /// `_multiDrawCount` after the last [`update_draw_parameters`](Self::update_draw_parameters):
    /// the instances drawn, before merging.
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

    /// `_updateDrawParameters( camera, geometry, material, 'merged',
    /// indirectTexture )`, which `batch()`'s `OnObjectUpdate` runs for every
    /// draw of the batch with that draw's camera — a shadow pass's included.
    ///
    /// `transparent` and `wireframe` are the drawn material's, which a
    /// `scene.overrideMaterial` makes another than the batch's own. `call_depth`
    /// is `renderer._callDepth`: 0 for the outermost render.
    #[doc(hidden)]
    pub fn update_draw_parameters(
        &mut self,
        matrix_world: &Matrix4,
        camera: &BatchCamera,
        transparent: bool,
        wireframe: bool,
        call_depth: u32,
    ) {
        // If visibility has not changed and frustum culling and object sorting
        // is not required then skip iterating over all items.
        if !self.visibility_changed && !self.per_object_frustum_culled && !self.sort_objects {
            return;
        }

        // The wireframe index has a line per triangle edge, twice the vertices
        // to draw.
        let multi_draw_multiplier = if wireframe { 2 } else { 1 };

        // Prepare the frustum in the local frame.
        let mut frustums: Vec<Frustum> = Vec::new();
        if self.per_object_frustum_culled {
            let mut own = Matrix4::identity();
            own.multiply_matrices(&camera.projection_matrix, &camera.matrix_world_inverse);
            let cameras = match camera.sub_cameras.as_slice() {
                [] => std::slice::from_ref(&own),
                sub_cameras => sub_cameras,
            };
            frustums.extend(cameras.iter().map(|m| {
                let mut m = *m;
                m.multiply(matrix_world);
                let mut frustum = Frustum::default();
                frustum.set_from_projection_matrix(
                    &m,
                    camera.coordinate_system,
                    camera.reversed_depth,
                );
                frustum
            }));
        }

        let mut list: Vec<MultiDrawItem> = Vec::new();

        // The camera position and forward axis in the batch's local frame.
        let mut camera_position = Vector3::ZERO;
        let mut forward = Vector3::new(0.0, 0.0, -1.0);
        if self.sort_objects {
            let mut inverse = *matrix_world;
            inverse.invert();
            camera_position.set_from_matrix_position(&camera.matrix_world);
            camera_position.apply_matrix4(&inverse);
            forward.transform_direction(&camera.matrix_world);
            forward.transform_direction(&inverse);
        }

        for i in 0..self.instance_info.len() {
            let info = self.instance_info[i];
            if !(info.visible && info.active) {
                continue;
            }
            let geometry_id = info.geometry_index;
            let mut z = 0.0;
            if self.sort_objects || self.per_object_frustum_culled {
                // The bounds in the batch's frame.
                let Some(mut sphere) = self.bounding_sphere_at(geometry_id) else {
                    continue;
                };
                sphere.apply_matrix4(&self.matrix_at(i));

                if self.per_object_frustum_culled
                    && !frustums.iter().any(|f| f.intersects_sphere(&sphere))
                {
                    continue;
                }
                // The distance from the camera, used for sorting.
                let mut temp = Vector3::ZERO;
                temp.sub_vectors(&sphere.center, &camera_position);
                z = temp.dot(&forward);
            }
            let range = &self.geometry_info[geometry_id];
            list.push(MultiDrawItem {
                start: range.start,
                count: range.count,
                z,
                index: i,
            });
        }

        // Sort the draw ranges and prep for rendering.
        if self.sort_objects {
            match self.custom_sort.clone() {
                // `list.sort( material.transparent ? sortTransparent : sortOpaque )`.
                None if transparent => list.sort_by(|a, b| b.z.total_cmp(&a.z)),
                None => list.sort_by(|a, b| a.z.total_cmp(&b.z)),
                Some(sort) => {
                    let context = SortContext {
                        camera_far: camera.far,
                        // `this.material`, whichever material is drawn.
                        transparent: self.mesh.material.as_ref().is_some_and(|m| m.transparent),
                        max_instance_count: self.max_instance_count,
                    };
                    sort(&mut list, &context);
                }
            }
        }

        self.merged_draws.clear();
        for (i, item) in list.iter().enumerate() {
            let first_index = (item.start * multi_draw_multiplier) as u32;
            let index_count = (item.count * multi_draw_multiplier) as u32;
            match self.merged_draws.last_mut() {
                Some(last)
                    if last.first_index == first_index && last.index_count == index_count =>
                {
                    last.instance_count += 1;
                }
                _ => self.merged_draws.push(SubDraw {
                    first_index,
                    index_count,
                    instance_count: 1,
                    first_instance: i as u32,
                }),
            }
        }

        self.indirect_texture_for(call_depth).with_u32_mut(|data| {
            for (entry, item) in data.iter_mut().zip(&list) {
                *entry = item.index as u32;
            }
        });

        self.multi_draw_count = list.len();
        self.visibility_changed = false;
    }
}

/// `index ? index.getX( i ) : i`.
fn index_at(geometry: &BufferGeometry, i: usize) -> usize {
    match &geometry.index {
        Some(Index::U16(v)) => v[i] as usize,
        Some(Index::U32(v)) => v[i] as usize,
        None => i,
    }
}

/// `_initMatricesTexture()`: one matrix is four RGBA texels, and the side is
/// rounded up to a multiple of four so a matrix never straddles two rows.
fn init_matrices_texture(max_instance_count: usize) -> DataTexture {
    let mut size = ((max_instance_count * 4) as f64).sqrt();
    size = (size / 4.0).ceil() * 4.0;
    let size = (size.max(4.0)) as u32;
    DataTexture::new_f32(vec![0.0; (size * size * 4) as usize], size, size)
}

/// `_createIndirectTexture()`.
fn create_indirect_texture(max_instance_count: usize) -> DataTexture {
    let size = (max_instance_count as f64).sqrt().ceil().max(1.0) as u32;
    DataTexture::new_u32(vec![0; (size * size) as usize], size, size)
}

/// `copyAttributeData( src, target, targetOffset )` from
/// `BatchedMesh.js`'s utils: a straight typed-array copy when both arrays are
/// the same kind and `src` is not interleaved, otherwise through the
/// component getters and setters (which denormalize and renormalize).
fn copy_attribute_data(src: &BufferAttribute, target: &mut BufferAttribute, target_offset: usize) {
    let item_size = target.item_size;
    if src.is_interleaved() || src.kind() != target.kind() {
        for i in 0..src.count() {
            for c in 0..item_size {
                target.set_component(i + target_offset, c, src.get_component(i, c));
            }
        }
    } else {
        let src = src.data();
        let mut dst = target.data_mut();
        for i in 0..src.len() {
            dst.set(target_offset * item_size + i, src.get(i));
        }
    }
    target.set_needs_update();
}
