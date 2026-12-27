//! Port of `three.js/examples/jsm/lighting/vxgi/VXGISceneCollector.js`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, Layers, ObjectRef};
use crate::materials::{MaterialKind, MeshBasicNodeMaterial, Side};
use crate::math::{Box3, Color, ColorSpace, Matrix4, Vector2, Vector3};
use crate::objects::{Mesh, Payload};
use crate::textures::Texture;

const IMAGE_SAMPLE_SIZE: usize = 64;

const POSITION_QUANTIZATION: f64 = 131072.0;

/// Number of floats per triangle record: three positions (vec4 each, w
/// unused), albedo (rgb + side flag) and emissive (rgb + unused).
pub(super) const TRIANGLE_STRIDE: usize = 20;

/// `_srgbLUT[ value ]`, before three stores it as a float32.
fn srgb_to_linear(value: u8) -> f64 {
    let c = f64::from(value) / 255.0;
    let linear = if c < 0.04045 {
        c * 0.0773993808
    } else {
        (c * 0.9478672986 + 0.0521327014).powf(2.4)
    };
    f64::from(linear as f32)
}

/// `getImageSampler()`'s result: a picture small enough to look triangle
/// colours up in.
struct ImageSampler {
    data: Vec<u8>,
    width: usize,
    height: usize,
    srgb: bool,
}

/// `getImageSampler()`. `None` for a texture with no 8-bit RGBA texels on the
/// CPU: a compressed, float, storage or render target texture.
///
/// Three draws a decoded picture into a 64x64 canvas with
/// `imageSmoothingQuality = 'high'`, whose filter belongs to the browser. This
/// averages the area each of the 64x64 texels covers, over premultiplied
/// colours as a canvas does.
fn image_sampler(texture: &Texture) -> Option<ImageSampler> {
    let inner = texture.borrow();
    let data = inner.data.as_ref()?;
    let (width, height) = (inner.width as usize, inner.height as usize);
    if inner.format.remove_srgb_suffix() != wgpu::TextureFormat::Rgba8Unorm
        || width == 0
        || height == 0
        || data.len() != width * height * 4
    {
        return None;
    }
    let srgb = inner.color_space == ColorSpace::Srgb;
    if inner.is_data_texture {
        return Some(ImageSampler {
            data: data.clone(),
            width,
            height,
            srgb,
        });
    }
    let size = IMAGE_SAMPLE_SIZE;
    let weights = |length: usize| -> Vec<Vec<(usize, f64)>> {
        (0..size)
            .map(|i| resample_weights(i, length, size))
            .collect()
    };
    let (columns, rows) = (weights(width), weights(height));
    let mut resized = Vec::with_capacity(size * size * 4);
    for row in &rows {
        for column in &columns {
            let mut sum = [0.0; 4];
            for &(y, wy) in row {
                for &(x, wx) in column {
                    let texel = &data[(y * width + x) * 4..][..4];
                    let alpha = f64::from(texel[3]) / 255.0 * wx * wy;
                    for channel in 0..3 {
                        sum[channel] += f64::from(texel[channel]) * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            for channel in &sum[..3] {
                resized.push(if sum[3] > 0.0 {
                    (channel / sum[3]).round() as u8
                } else {
                    0
                });
            }
            resized.push((sum[3] * 255.0).round() as u8);
        }
    }
    Some(ImageSampler {
        data: resized,
        width: size,
        height: size,
        srgb,
    })
}

/// The source texels that target texel `i` of `size` covers in a row of
/// `length`, with weights that sum to one: the covered area when shrinking,
/// the two neighbours when enlarging.
fn resample_weights(i: usize, length: usize, size: usize) -> Vec<(usize, f64)> {
    let scale = length as f64 / size as f64;
    if scale < 1.0 {
        let center = ((i as f64 + 0.5) * scale - 0.5).max(0.0);
        let first = center.floor();
        let last = length - 1;
        return vec![
            ((first as usize).min(last), 1.0 - (center - first)),
            ((first as usize + 1).min(last), center - first),
        ];
    }
    let (start, end) = (i as f64 * scale, (i as f64 + 1.0) * scale);
    (start.floor() as usize..(end.ceil() as usize).min(length))
        .map(|texel| {
            let covered = end.min(texel as f64 + 1.0) - start.max(texel as f64);
            (texel, covered / scale)
        })
        .collect()
}

/// `sampleTexture()`: the texture's linear colour and its alpha at `uv`.
fn sample_texture(texture: &Texture, sampler: &ImageSampler, uv: Vector2) -> (Color, f64) {
    let uv = texture.transform_uv(uv);
    let texel = |coordinate: f64, size: usize| {
        (coordinate * size as f64)
            .floor()
            .clamp(0.0, size as f64 - 1.0) as usize
    };
    let (x, y) = (texel(uv.x, sampler.width), texel(uv.y, sampler.height));
    let data = &sampler.data[(y * sampler.width + x) * 4..][..4];
    let channel = |value: u8| {
        if sampler.srgb {
            srgb_to_linear(value)
        } else {
            f64::from(value) / 255.0
        }
    };
    (
        Color::new(channel(data[0]), channel(data[1]), channel(data[2])),
        f64::from(data[3]) / 255.0,
    )
}

/// `getMaterialInfo()`.
struct MaterialInfo {
    unlit: bool,
    side: f32,
    opacity: f64,
    alpha_test: f64,
    color: Color,
    emissive: Color,
    map: Option<(Texture, Rc<ImageSampler>)>,
    emissive_map: Option<(Texture, Rc<ImageSampler>)>,
}

/// The samplers made so far, by texture id. A texture that cannot be read is
/// remembered as `None`.
type ImageCache = HashMap<usize, Option<Rc<ImageSampler>>>;

fn material_info(material: &MeshBasicNodeMaterial, images: &mut ImageCache) -> MaterialInfo {
    let unlit = material.kind == MaterialKind::Basic;
    let mut sampled = |map: &Option<Texture>| {
        let map = map.as_ref()?;
        let sampler = images
            .entry(map.id())
            .or_insert_with(|| image_sampler(map).map(Rc::new))
            .clone()?;
        Some((map.clone(), sampler))
    };
    let mut emissive = material.emissive;
    emissive.multiply_scalar(material.emissive_intensity);
    MaterialInfo {
        unlit,
        side: match material.side {
            Side::Front => 0.0,
            Side::Back => 1.0,
            Side::Double => 2.0,
        },
        opacity: if material.transparent {
            material.opacity
        } else {
            1.0
        },
        alpha_test: material.alpha_test,
        color: material.color,
        emissive,
        map: sampled(&material.map),
        emissive_map: if unlit {
            None
        } else {
            sampled(&material.emissive_map)
        },
    }
}

/// `isVoxelizable()`: whether the object contributes geometry to the volume.
/// Three also takes a set of objects to skip, which nothing upstream fills.
fn is_voxelizable(object: &ObjectRef, layers: &Layers) -> bool {
    let object = object.borrow();
    object.payload.is_mesh()
        && !object.payload.is_batched_mesh()
        && layers.test(&object.layers)
        && object.payload.mesh().is_some_and(|mesh| !mesh.is_sky_mesh)
}

/// `computeSceneBounds()`: the world-space box of all voxelizable meshes.
pub(super) fn compute_scene_bounds(scene: &ObjectRef, layers: &Layers) -> Box3 {
    let mut target = Box3::default();
    target.make_empty();
    scene.traverse_visible(&mut |object| {
        if is_voxelizable(object, layers) {
            target.expand_by_object(object, true);
        }
    });
    target
}

/// `collectSceneTriangles()`'s options.
pub(super) struct CollectOptions<'a> {
    /// Triangles outside these bounds are skipped.
    pub bounds: Box3,
    /// Objects must pass this layer test.
    pub layers: &'a Layers,
    /// Size of a sub-voxel in world units.
    pub sub_voxel_size: f64,
    /// Maximum triangle edge length in sub-voxels before subdivision.
    pub max_edge: f64,
    /// Triangles with lower opacity are skipped.
    pub min_opacity: f64,
}

/// `collectSceneTriangles()`: the triangles of all meshes in the scene as
/// flat, world-space records of [`TRIANGLE_STRIDE`] floats. Albedo and
/// emissive colours are resolved per triangle on the CPU (material colour
/// multiplied with a texture lookup at the triangle's centroid). Large
/// triangles are subdivided so every record covers a bounded number of
/// voxels.
pub(super) fn collect_scene_triangles(scene: &ObjectRef, options: &CollectOptions) -> Vec<f32> {
    let mut collector = Collector {
        options,
        images: HashMap::new(),
        buffer: Vec::new(),
        max_edge_sq: (options.max_edge * options.sub_voxel_size).powi(2),
    };
    scene.traverse_visible(&mut |object| {
        if is_voxelizable(object, options.layers) {
            let object = object.borrow();
            let mesh = object.payload.mesh().expect("a voxelizable mesh");
            for_each_instance(&object.payload, &object.matrix_world, |matrix| {
                collector.process_mesh(mesh, matrix)
            });
        }
    });
    collector.buffer
}

/// The world matrix of a mesh, or of each instance of an `InstancedMesh`.
fn for_each_instance(
    payload: &Payload,
    matrix_world: &Matrix4,
    mut callback: impl FnMut(&Matrix4),
) {
    match payload.instanced_mesh() {
        Some(instanced) => {
            for i in 0..instanced.count {
                let mut matrix = instanced.matrix_at(i);
                matrix.premultiply(matrix_world);
                callback(&matrix);
            }
        }
        None => callback(matrix_world),
    }
}

/// `Array.isArray( mesh.material ) ? mesh.material : [ mesh.material ]`, with
/// the default material three's `Mesh` constructor supplies for a missing one.
fn mesh_materials(mesh: &Mesh) -> Vec<MeshBasicNodeMaterial> {
    if !mesh.materials.is_empty() {
        return mesh.materials.clone();
    }
    vec![mesh.material.clone().unwrap_or_default()]
}

struct Collector<'a> {
    options: &'a CollectOptions<'a>,
    images: ImageCache,
    buffer: Vec<f32>,
    max_edge_sq: f64,
}

impl Collector<'_> {
    /// `emit()`: the triangle's record, or the records of the pieces it is
    /// split into along its longest edge.
    fn emit(&mut self, triangle: [Vector3; 3], albedo: &Color, emissive: &Color, side: f32) {
        let midpoint = |a: &Vector3, b: &Vector3| {
            Vector3::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, (a.z + b.z) * 0.5)
        };
        let mut stack = vec![triangle];
        while let Some([a, b, c]) = stack.pop() {
            let ab_sq = b.distance_to_squared(&a);
            let bc_sq = c.distance_to_squared(&b);
            let ca_sq = a.distance_to_squared(&c);
            let longest = ab_sq.max(bc_sq).max(ca_sq);
            if longest > self.max_edge_sq {
                // split along the longest edge
                if longest == ab_sq {
                    let m = midpoint(&a, &b);
                    stack.push([a, m, c]);
                    stack.push([m, b, c]);
                } else if longest == bc_sq {
                    let m = midpoint(&b, &c);
                    stack.push([a, b, m]);
                    stack.push([a, m, c]);
                } else {
                    let m = midpoint(&c, &a);
                    stack.push([a, b, m]);
                    stack.push([m, b, c]);
                }
                continue;
            }
            for p in [a, b, c] {
                self.buffer
                    .extend([p.x as f32, p.y as f32, p.z as f32, 0.0]);
            }
            for (color, w) in [(albedo, side), (emissive, 0.0)] {
                self.buffer
                    .extend([color.r as f32, color.g as f32, color.b as f32, w]);
            }
        }
    }

    fn process_mesh(&mut self, mesh: &Mesh, matrix_world: &Matrix4) {
        let geometry = &mesh.geometry;
        let Some(position) = geometry.get_attribute("position") else {
            return;
        };
        let materials = mesh_materials(mesh);
        let vertex_count = corner_count(geometry, position);
        let whole = crate::core::Group {
            start: 0,
            count: vertex_count,
            material_index: 0,
        };
        let groups = if mesh.materials.is_empty() || geometry.groups.is_empty() {
            std::slice::from_ref(&whole)
        } else {
            &geometry.groups[..]
        };
        let range = geometry.draw_range;
        let range_end = match range.count {
            Some(count) => vertex_count.min(range.start.saturating_add(count)),
            None => vertex_count,
        };

        for group in groups {
            let Some(material) = materials.get(group.material_index) else {
                continue;
            };
            if !material.visible {
                continue;
            }
            let info = material_info(material, &mut self.images);
            if info.opacity < self.options.min_opacity {
                continue;
            }
            let uv_of = |map: &Option<(Texture, Rc<ImageSampler>)>| {
                let (map, _) = map.as_ref()?;
                match map.channel() {
                    0 => geometry.get_attribute("uv"),
                    channel => geometry.get_attribute(&format!("uv{channel}")),
                }
            };
            let map = info.map.as_ref().zip(uv_of(&info.map));
            let emissive_map = info.emissive_map.as_ref().zip(uv_of(&info.emissive_map));

            let start = group.start.max(range.start);
            let end = group.start.saturating_add(group.count).min(range_end);
            for i in (start..end).step_by(3) {
                if i + 2 >= end {
                    break;
                }
                let corners = [0, 1, 2].map(|corner| corner_vertex(geometry, i + corner));
                let triangle = corners.map(|vertex| {
                    let mut p = position.get_vector3(vertex);
                    p.apply_matrix4(matrix_world);
                    p
                });

                // skip triangles outside the volume
                let mut bounds = Box3::default();
                bounds.make_empty();
                for p in &triangle {
                    bounds.expand_by_point(p);
                }
                if !self.options.bounds.intersects_box(&bounds) {
                    continue;
                }
                // skip degenerate triangles
                if bounds.min.distance_to_squared(&bounds.max) < 1e-14 {
                    continue;
                }

                // resolve colors
                let mut alpha = info.opacity;
                let mut albedo = info.color;
                if let Some(((map, sampler), uv)) = map {
                    let (color, a) = sample_texture(map, sampler, centroid(uv, corners));
                    alpha *= a;
                    albedo.multiply(&color);
                }
                if info.alpha_test > 0.0 && alpha < info.alpha_test {
                    continue;
                }
                if alpha < self.options.min_opacity {
                    continue;
                }
                let emissive;
                if info.unlit {
                    emissive = albedo;
                    albedo = Color::new(0.0, 0.0, 0.0);
                } else {
                    let mut color = info.emissive;
                    if let Some(((map, sampler), uv)) = emissive_map {
                        color.multiply(&sample_texture(map, sampler, centroid(uv, corners)).0);
                    }
                    emissive = color;
                }
                self.emit(triangle, &albedo, &emissive, info.side);
            }
        }
    }
}

/// `index !== null ? index.count : position.count`.
fn corner_count(geometry: &BufferGeometry, position: &BufferAttribute) -> usize {
    match &geometry.index {
        Some(index) => index.count(),
        None => position.count(),
    }
}

/// `index !== null ? index.getX( i ) : i`.
fn corner_vertex(geometry: &BufferGeometry, i: usize) -> usize {
    match &geometry.index {
        Some(index) => index.get_x(i),
        None => i,
    }
}

/// The vertices of each whole triangle of the geometry.
fn triangles<'a>(
    geometry: &'a BufferGeometry,
    position: &BufferAttribute,
) -> impl Iterator<Item = [usize; 3]> + 'a {
    let count = corner_count(geometry, position);
    (0..count / 3).map(move |t| [0, 1, 2].map(|corner| corner_vertex(geometry, t * 3 + corner)))
}

fn centroid(uv: &BufferAttribute, corners: [usize; 3]) -> Vector2 {
    let sum = |component| {
        corners
            .iter()
            .map(|&vertex| uv.get_component(vertex, component))
            .sum::<f64>()
            * (1.0 / 3.0)
    };
    Vector2::new(sum(0), sum(1))
}

/// `computeSolidVoxels()`'s options.
pub(super) struct SolidOptions<'a> {
    /// The minimum corner of the voxel grid.
    pub bounds_min: Vector3,
    /// The size of a voxel in world units.
    pub voxel_size: f64,
    /// The number of voxels per axis.
    pub grid_size: [usize; 3],
    /// Objects must pass this layer test.
    pub layers: &'a Layers,
}

/// `computeSolidVoxels()`: marks the sub-voxels inside closed meshes, so cones
/// starting within an object are blocked. Only meshes with visible, opaque and
/// single-sided materials whose geometry is closed and faces outwards are
/// filled. `target` has one byte per voxel, which receives the 2x2x2 sub-voxel
/// bits of the interiors.
pub(super) fn compute_solid_voxels(scene: &ObjectRef, options: &SolidOptions, target: &mut [u8]) {
    let mut closed_geometries = HashMap::new();
    scene.traverse_visible(&mut |object| {
        if !is_voxelizable(object, options.layers) {
            return;
        }
        let object = object.borrow();
        let mesh = object.payload.mesh().expect("a voxelizable mesh");
        if !has_solid_materials(mesh) {
            return;
        }
        let geometry = &mesh.geometry;
        let closed = *closed_geometries
            .entry(geometry.id())
            .or_insert_with(|| is_closed(geometry) && faces_outwards(geometry));
        if closed {
            for_each_instance(&object.payload, &object.matrix_world, |matrix| {
                fill_interior(geometry, matrix, options, target)
            });
        }
    });
}

/// `hasSolidMaterials()`: whether every material renders an opaque,
/// single-sided surface.
fn has_solid_materials(mesh: &Mesh) -> bool {
    mesh_materials(mesh).iter().all(|material| {
        material.visible
            && material.side == Side::Front
            && !material.transparent
            && material.alpha_test <= 0.0
    })
}

/// `isClosed()`: whether every edge is shared by an even number of triangles.
/// Vertices with the same position (e.g. at uv seams) are one vertex. Three
/// hashes both by hand; the outcome does not depend on the hash.
fn is_closed(geometry: &BufferGeometry) -> bool {
    let Some(position) = geometry.get_attribute("position") else {
        return false;
    };
    let mut bounds = Box3::default();
    bounds.set_from_buffer_attribute(position);
    let (min, size) = (bounds.min, bounds.get_size());
    let quantize = |value: f64, min: f64, size: f64| {
        ((value - min) * (POSITION_QUANTIZATION / size.max(1e-9)) + 0.5).floor() as i32
    };
    let mut ids = HashMap::new();
    let vertices: Vec<usize> = (0..position.count())
        .map(|i| {
            let p = position.get_vector3(i);
            let key = (
                quantize(p.x, min.x, size.x),
                quantize(p.y, min.y, size.y),
                quantize(p.z, min.z, size.z),
            );
            let next = ids.len();
            *ids.entry(key).or_insert(next)
        })
        .collect();

    let mut open_edges = HashSet::new();
    for corners in triangles(geometry, position) {
        let [a, b, c] = corners.map(|vertex| vertices[vertex]);
        if a == b || b == c || c == a {
            continue;
        }
        for (a, b) in [(a, b), (b, c), (c, a)] {
            let edge = (a.min(b), a.max(b));
            if !open_edges.remove(&edge) {
                open_edges.insert(edge);
            }
        }
    }
    open_edges.is_empty()
}

/// `facesOutwards()`: whether the triangles of a closed geometry face outwards
/// (positive signed volume).
fn faces_outwards(geometry: &BufferGeometry) -> bool {
    let Some(position) = geometry.get_attribute("position") else {
        return false;
    };
    if position.count() == 0 {
        return false;
    }
    let origin = position.get_vector3(0);
    let mut volume = 0.0;
    for corners in triangles(geometry, position) {
        let [a, b, c] = corners.map(|vertex| {
            let mut p = position.get_vector3(vertex);
            p.sub(&origin);
            p
        });
        volume += a.dot(&b.crossed(&c));
    }
    volume > 0.0
}

/// `fillInterior()`: marks the sub-voxels between pairs of surface crossings
/// along each sub-voxel column in x.
fn fill_interior(
    geometry: &BufferGeometry,
    matrix: &Matrix4,
    options: &SolidOptions,
    target: &mut [u8],
) {
    let Some(position) = geometry.get_attribute("position") else {
        return;
    };
    let inv_sub_voxel = 2.0 / options.voxel_size;
    let [grid_x, grid_y, grid_z] = options.grid_size;
    let (columns_y, columns_z, length) = (grid_y * 2, grid_z * 2, grid_x * 2);
    let mut columns: HashMap<(usize, usize), Vec<f64>> = HashMap::new();

    for corners in triangles(geometry, position) {
        let [a, mut b, mut c] = corners.map(|vertex| {
            let mut p = position.get_vector3(vertex);
            p.apply_matrix4(matrix)
                .sub(&options.bounds_min)
                .multiply_scalar(inv_sub_voxel);
            p
        });
        let area = edge_function(&a, &b, c.y, c.z);
        if area == 0.0 {
            continue;
        }
        if area < 0.0 {
            std::mem::swap(&mut b, &mut c);
        }
        // the columns whose centers lie in the triangle's range
        let range = |values: [f64; 3], columns: usize| {
            let min = values.into_iter().fold(f64::INFINITY, f64::min);
            let max = values.into_iter().fold(f64::NEG_INFINITY, f64::max);
            let first = (min - 0.5).ceil().max(0.0) as i64;
            let last = (max - 0.5).floor().min(columns as f64 - 1.0) as i64;
            first..=last
        };
        for k in range([a.z, b.z, c.z], columns_z) {
            for j in range([a.y, b.y, c.y], columns_y) {
                let (y, z) = (j as f64 + 0.5, k as f64 + 0.5);
                let wa = edge_function(&b, &c, y, z);
                let wb = edge_function(&c, &a, y, z);
                let wc = edge_function(&a, &b, y, z);
                if is_inside(wa, &b, &c) && is_inside(wb, &c, &a) && is_inside(wc, &a, &b) {
                    columns
                        .entry((j as usize, k as usize))
                        .or_default()
                        .push((wa * a.x + wb * b.x + wc * c.x) / (wa + wb + wc));
                }
            }
        }
    }

    for ((j, k), mut crossings) in columns {
        if crossings.len() % 2 != 0 {
            continue;
        }
        crossings.sort_by(f64::total_cmp);
        let offset = grid_x * ((j >> 1) + grid_y * (k >> 1));
        let bits_yz = ((j & 1) << 1) | ((k & 1) << 2);
        for pair in crossings.chunks(2) {
            let i0 = (pair[0] - 0.5).ceil().max(0.0) as usize;
            let i1 = (pair[1] - 0.5).ceil().clamp(0.0, length as f64) as usize;
            for i in i0..i1 {
                target[offset + (i >> 1)] |= 1 << ((i & 1) | bits_yz);
            }
        }
    }
}

/// `edgeFunction()`: the edge function of the edge from `a` to `b` at the given
/// point in the yz plane. As in the watertight ray/triangle test, the vertices
/// are taken relative to the point, so a shared edge evaluates exactly opposite
/// for both of its triangles.
fn edge_function(a: &Vector3, b: &Vector3, y: f64, z: f64) -> f64 {
    (a.y - y) * (b.z - z) - (a.z - z) * (b.y - y)
}

/// `isInside()`: the inside test for an edge function value. Points on an edge
/// belong to one triangle only (top-left rule).
fn is_inside(w: f64, a: &Vector3, b: &Vector3) -> bool {
    if w != 0.0 {
        return w > 0.0;
    }
    let dz = b.z - a.z;
    dz < 0.0 || (dz == 0.0 && b.y > a.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometries::{box_geometry, plane_geometry};
    use crate::objects::Scene;

    fn red() -> MeshBasicNodeMaterial {
        let mut material = MeshBasicNodeMaterial::standard(Color::new(1.0, 0.0, 0.0), 1.0, 0.0);
        material.emissive = Color::new(0.0, 0.5, 0.0);
        material.emissive_intensity = 2.0;
        material
    }

    fn scene_with(mesh: ObjectRef) -> Scene {
        let scene = Scene::new();
        scene.add(&mesh);
        scene.update_matrix_world();
        scene
    }

    fn collect(scene: &Scene, max_edge: f64) -> Vec<f32> {
        let layers = Layers::new();
        collect_scene_triangles(
            &scene.node,
            &CollectOptions {
                bounds: compute_scene_bounds(&scene.node, &layers),
                layers: &layers,
                sub_voxel_size: 1.0,
                max_edge,
                min_opacity: 0.1,
            },
        )
    }

    #[test]
    fn a_record_holds_world_positions_and_resolved_colours() {
        let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), red());
        mesh.borrow_mut().position.set(1.0, 0.0, 0.0);
        let data = collect(&scene_with(mesh), 100.0);
        assert_eq!(data.len(), 2 * TRIANGLE_STRIDE);
        assert_eq!(data[..4], [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(data[12..20], [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_large_triangle_is_split_until_its_edges_fit() {
        let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), red());
        let data = collect(&scene_with(mesh), 1.5);
        assert!(data.len() > 2 * TRIANGLE_STRIDE);
        let mut area = 0.0;
        for record in data.chunks(TRIANGLE_STRIDE) {
            let p = |i: usize| {
                Vector3::new(record[i].into(), record[i + 1].into(), record[i + 2].into())
            };
            let (a, b, c) = (p(0), p(4), p(8));
            for (from, to) in [(a, b), (b, c), (c, a)] {
                assert!(from.distance_to(&to) <= 1.5);
            }
            let (mut ab, mut ac) = (b, c);
            ab.sub(&a);
            ac.sub(&a);
            area += ab.crossed(&ac).length() / 2.0;
        }
        assert!((area - 4.0).abs() < 1e-6, "{area}");
    }

    #[test]
    fn an_unlit_material_is_all_emission_and_a_map_tints_it() {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = Color::new(1.0, 1.0, 1.0);
        material.map = Some(Texture::data_rgba8(1, 1, vec![255, 0, 51, 255]));
        let mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
        let data = collect(&scene_with(mesh), 100.0);
        assert_eq!(data[12..15], [0.0, 0.0, 0.0]);
        assert_eq!(data[16..19], [1.0, 0.0, 0.2]);
    }

    #[test]
    fn a_picture_is_averaged_down_to_64_texels() {
        // Columns alternate black and white, so every averaged texel is grey.
        let data: Vec<u8> = (0..128 * 128)
            .flat_map(|i| {
                [if i % 2 == 0 { 0 } else { 255 }; 3]
                    .into_iter()
                    .chain([255])
            })
            .collect();
        let sampler = image_sampler(&Texture::new(128, 128, Some(data))).unwrap();
        assert_eq!((sampler.width, sampler.height), (64, 64));
        assert!(sampler.data.chunks(4).all(|t| t == [128, 128, 128, 255]));
    }

    #[test]
    fn a_box_is_closed_and_a_plane_is_not() {
        assert!(is_closed(&box_geometry(1.0, 2.0, 3.0, 1, 1, 1)));
        assert!(faces_outwards(&box_geometry(1.0, 2.0, 3.0, 1, 1, 1)));
        assert!(!is_closed(&plane_geometry(1.0, 1.0, 1, 1)));
    }

    #[test]
    fn the_inside_of_a_box_is_filled() {
        let scene = scene_with(Mesh::new(
            Rc::new(box_geometry(2.0, 2.0, 2.0, 1, 1, 1)),
            red(),
        ));
        let layers = Layers::new();
        let mut solid = vec![0; 4 * 4 * 4];
        compute_solid_voxels(
            &scene.node,
            &SolidOptions {
                bounds_min: Vector3::new(-2.0, -2.0, -2.0),
                voxel_size: 1.0,
                grid_size: [4, 4, 4],
                layers: &layers,
            },
            &mut solid,
        );
        for (i, bits) in solid.iter().enumerate() {
            let inside = [i % 4, i / 4 % 4, i / 16]
                .iter()
                .all(|axis| (1..3).contains(axis));
            assert_eq!(*bits, if inside { 0xFF } else { 0 }, "voxel {i}");
        }
    }

    #[test]
    fn a_sky_is_not_voxelized() {
        let sky = crate::addons::objects::SkyMesh::new();
        let scene = scene_with(sky.mesh.clone());
        assert!(compute_scene_bounds(&scene.node, &Layers::new()).is_empty());
        assert!(collect(&scene, 100.0).is_empty());
    }
}
