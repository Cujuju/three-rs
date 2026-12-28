//! `GeometryParser`.

use std::collections::HashMap;

use super::deformer::{Deformers, MorphTarget, Skeleton};
use super::layer::{at, Corner, Layer, Shared};
use super::nurbs::NurbsCurve;
use super::transform::TransformData;
use super::tree::{error, File, Id, Node, Relations};
use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::extras::shape_utils::triangulate_shape;
use crate::loaders::js_text::parse_int;
use crate::math::{Matrix3, Matrix4, Vector2, Vector3, Vector4};

/// The bones a vertex can have.
const MAX_WEIGHTS: usize = 4;

/// A `BufferGeometry` and what three hangs on it.
pub(super) struct Geometry {
    pub geometry: BufferGeometry,
    /// `FBX_Deformer !== undefined`.
    pub is_skinned: bool,
    /// The `name` of each morph attribute.
    pub morph_names: Vec<String>,
}

impl From<BufferGeometry> for Geometry {
    fn from(geometry: BufferGeometry) -> Self {
        Self {
            geometry,
            is_skinned: false,
            morph_names: Vec::new(),
        }
    }
}

/// `new GeometryParser().parse( deformers )`.
pub(super) fn parse(file: &File, deformers: &Deformers) -> Result<HashMap<Id, Geometry>, Error> {
    let mut parser = GeometryParser {
        file,
        deformers,
        shared: Shared::default(),
        negative_material_indices: false,
        extra_weights: false,
    };
    let mut geometries = HashMap::new();
    for (id, node) in file.class("Geometry") {
        let geometry = match node.attr_type.as_deref() {
            Some("Mesh") => parser.mesh(file.connections.of(id)?, node)?,
            Some("NurbsCurve") => Some(nurbs(node)?.into()),
            // Morph targets, which their mesh reads.
            _ => None,
        };
        if let Some(geometry) = geometry {
            geometries.insert(id, geometry);
        }
    }
    if parser.negative_material_indices {
        eprintln!("THREE.FBXLoader: The FBX file contains invalid (negative) material indices. The asset might not render as expected.");
    }
    if parser.extra_weights {
        eprintln!("THREE.FBXLoader: Vertex has more than 4 skinning weights assigned to vertex. Deleting additional weights.");
    }
    Ok(geometries)
}

/// `geoInfo`.
#[derive(Default)]
struct Info<'a> {
    positions: &'a [f64],
    /// What polygons are triangulated by: a morph target's base mesh.
    base_positions: &'a [f64],
    indices: &'a [f64],
    color: Option<Layer<'a>>,
    material: Option<Layer<'a>>,
    normal: Option<Layer<'a>>,
    uvs: Vec<Layer<'a>>,
    /// Each vertex's bones and weights, for a skinned mesh.
    weights: Option<HashMap<usize, Vec<(usize, f64)>>>,
}

#[derive(Default)]
struct Buffers {
    vertex: Vec<f32>,
    normal: Vec<f32>,
    colors: Vec<f32>,
    uvs: Vec<Vec<f32>>,
    material_index: Vec<Option<f64>>,
    weights: Vec<f32>,
    weight_indices: Vec<u16>,
}

/// The corners of the polygon being read.
#[derive(Default)]
struct Face {
    vertices: Vec<f64>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 3]>,
    uvs: Vec<Vec<[f32; 2]>>,
    weights: Vec<[f32; MAX_WEIGHTS]>,
    weight_indices: Vec<[u16; MAX_WEIGHTS]>,
}

/// What a `Float32Array` makes of a value, or of undefined.
fn float(value: Option<f64>) -> f32 {
    value.unwrap_or(f64::NAN) as f32
}

struct GeometryParser<'a> {
    file: &'a File,
    deformers: &'a Deformers,
    shared: Shared,
    negative_material_indices: bool,
    extra_weights: bool,
}

impl GeometryParser<'_> {
    /// `parseMeshGeometry( relationships, geoNode, deformers )`.
    fn mesh(&mut self, relations: &Relations, node: &Node) -> Result<Option<Geometry>, Error> {
        // Geometry no model uses is not made.
        let Some(&(model, _)) = relations.parents.first() else {
            return Ok(None);
        };
        // The transform is the first model's; there is seldom another.
        let model = self.file.require("Model", model)?;
        let transform = TransformData::of_geometry(model)?.matrix(None);

        let deformers = self.deformers;
        let children = || relations.children.iter().map(|child| child.0);
        let skeleton = children().rev().find_map(|id| deformers.skeleton(id));
        let info = Info::new(node, skeleton)?;
        let buffers = self.buffers(&info);
        let mut result = Geometry::from(geometry(&info, buffers, &transform));
        result.is_skinned = skeleton.is_some();

        let targets: Vec<&MorphTarget> = children()
            .filter_map(|id| deformers.morph_targets.get(&id))
            .flatten()
            .collect();
        if children().any(|id| deformers.morph_targets.contains_key(&id)) {
            self.add_morph_targets(&mut result, &info, &targets, &transform)?;
        }
        Ok(Some(result))
    }

    /// `genBuffers( geoInfo )`.
    fn buffers(&mut self, info: &Info) -> Buffers {
        let mut buffers = Buffers::default();
        let mut face = Face::default();
        let mut polygon = 0;
        for (polygon_vertex, &index) in info.indices.iter().enumerate() {
            // The last vertex of a polygon is stored as its bitwise not.
            let end_of_face = index < 0.0;
            let vertex = if end_of_face { -index - 1.0 } else { index };
            let corner = Corner {
                polygon_vertex,
                polygon,
                vertex,
            };
            self.add_corner(&mut face, info, corner);
            let material = info.material.as_ref().filter(|m| !m.is_all_same());
            let mut material_index = material.map(|layer| self.shared.read(corner, layer)[0]);
            if let Some(Some(index)) = &mut material_index {
                if *index < 0.0 {
                    self.negative_material_indices = true;
                    *index = 0.0;
                }
            }
            self.read_uvs(&mut face, info, corner);
            if end_of_face {
                buffers.add_face(info, &face, material_index);
                face = Face::default();
                polygon += 1;
            }
        }
        buffers
    }

    fn add_corner(&mut self, face: &mut Face, info: &Info, corner: Corner) {
        face.vertices.push(corner.vertex);
        if let Some(layer) = &info.color {
            let [r, g, b, _] = self.shared.read(corner, layer);
            face.colors.push([r, g, b].map(float));
        }
        if let Some(table) = &info.weights {
            let bones = table.get(&(corner.vertex as usize));
            let (indices, weights) = self.strongest(bones.map_or(&[], Vec::as_slice));
            face.weights.push(weights);
            face.weight_indices.push(indices);
        }
        if let Some(layer) = &info.normal {
            let [x, y, z, _] = self.shared.read(corner, layer);
            face.normals.push([x, y, z].map(float));
        }
    }

    fn read_uvs(&mut self, face: &mut Face, info: &Info, corner: Corner) {
        face.uvs.resize_with(info.uvs.len(), Vec::new);
        for (layer, uvs) in info.uvs.iter().zip(&mut face.uvs) {
            let [u, v, ..] = self.shared.read(corner, layer);
            uvs.push([u, v].map(float));
        }
    }

    /// The four largest weights of a vertex, once it has more than four.
    fn strongest(&mut self, bones: &[(usize, f64)]) -> ([u16; MAX_WEIGHTS], [f32; MAX_WEIGHTS]) {
        let mut found = [(0, 0.0); MAX_WEIGHTS];
        if bones.len() <= MAX_WEIGHTS {
            found[..bones.len()].copy_from_slice(bones);
        } else {
            self.extra_weights = true;
            for &bone in bones {
                let mut current = bone;
                for other in &mut found {
                    if current.1 > other.1 {
                        std::mem::swap(&mut current, other);
                    }
                }
            }
        }
        // A `Uint16Array` wraps.
        (found.map(|bone| bone.0 as u16), found.map(|b| b.1 as f32))
    }

    /// `addMorphTargets( parentGeo, parentGeoNode, morphTargets, preTransform )`.
    fn add_morph_targets(
        &mut self,
        parent: &mut Geometry,
        base: &Info,
        targets: &[&MorphTarget],
        transform: &Matrix4,
    ) -> Result<(), Error> {
        parent.geometry.morph_targets_relative = true;
        // The positions are deltas, which a translation would shift.
        let mut transform = *transform;
        transform.set_position(0.0, 0.0, 0.0);
        let count = parent.geometry.position().map_or(0, BufferAttribute::count);
        let mut attributes = Vec::new();
        for target in targets {
            let Some(node) = self.file.object("Geometry", target.geometry) else {
                continue;
            };
            let sparse = node.numbers_or_empty("Vertices")?;
            let mut positions = vec![0.0; count * 3];
            for (i, &index) in node.numbers_or_empty("Indexes")?.iter().enumerate() {
                if index < 0.0 {
                    continue;
                }
                let to = (index as usize).saturating_mul(3);
                if let Some(to) = positions.get_mut(to..to.saturating_add(3)) {
                    for (axis, to) in to.iter_mut().enumerate() {
                        *to = f64::from(float(sparse.get(i * 3 + axis).copied()));
                    }
                }
            }
            let buffers = self.buffers(&Info {
                positions: &positions,
                base_positions: base.positions,
                indices: base.indices,
                ..Info::default()
            });
            let mut attribute = BufferAttribute::new(buffers.vertex, 3);
            attribute.apply_matrix4(&transform);
            attribute.name = target
                .name
                .as_ref()
                .filter(|name| !name.is_empty())
                .or(node.attr_name.as_ref())
                .cloned()
                .unwrap_or_default();
            parent.morph_names.push(attribute.name.clone());
            attributes.push(attribute);
        }
        parent.geometry.set_morph_attribute("position", attributes);
        Ok(())
    }
}

/// `geoNode[ key ][ 0 ]`, if the geometry has the layer at all.
fn first_layer<'a>(node: &'a Node, key: &str) -> Result<Option<&'a Node>, Error> {
    let Some(layers) = node.node(key) else {
        return Ok(None);
    };
    let first = layers.node("0");
    let first = first.ok_or_else(|| error(format!("{key} has no first layer")))?;
    Ok(Some(first))
}

impl<'a> Info<'a> {
    /// `parseGeoNode( geoNode, skeleton )`.
    fn new(node: &'a Node, skeleton: Option<&Skeleton>) -> Result<Self, Error> {
        let positions = node.numbers_or_empty("Vertices")?;
        let color = first_layer(node, "LayerElementColor")?.filter(|node| node.has("Colors"));
        let mut uvs = Vec::new();
        if let Some(layers) = node.node("LayerElementUV") {
            let layers = (0..).map_while(|i: usize| layers.node(&i.to_string()));
            for layer in layers.filter(|layer| layer.has("UV")) {
                uvs.push(Layer::uvs(layer)?);
            }
        }
        let weights = skeleton.map(|skeleton| {
            let mut table: HashMap<_, Vec<_>> = HashMap::new();
            for (bone, raw) in skeleton.raw_bones.iter().enumerate() {
                for (i, &vertex) in raw.indices.iter().enumerate() {
                    let weight = raw.weights.get(i).copied().unwrap_or(f64::NAN);
                    table
                        .entry(vertex as usize)
                        .or_default()
                        .push((bone, weight));
                }
            }
            table
        });
        Ok(Self {
            positions,
            base_positions: positions,
            indices: node.numbers_or_empty("PolygonVertexIndex")?,
            color: color.map(Layer::colors).transpose()?,
            material: first_layer(node, "LayerElementMaterial")?
                .map(Layer::materials)
                .transpose()?,
            normal: first_layer(node, "LayerElementNormal")?
                .map(Layer::normals)
                .transpose()?,
            uvs,
            weights,
        })
    }
}

impl Buffers {
    /// `genFace( buffers, geoInfo, … )`.
    fn add_face(&mut self, info: &Info, face: &Face, material_index: Option<Option<f64>>) {
        let triangles = if face.vertices.len() > 3 {
            triangulate(info.base_positions, &face.vertices)
        } else {
            vec![[0, 1, 2]]
        };
        self.uvs.resize_with(info.uvs.len(), Vec::new);
        // A polygon of one or two vertices is a triangle with undefined ones.
        fn push<const N: usize, T: Copy>(to: &mut Vec<T>, from: &[[T; N]], i: usize, none: T) {
            to.extend(from.get(i).copied().unwrap_or([none; N]));
        }
        for i in triangles.into_iter().flatten() {
            let vertex = face.vertices.get(i).copied().unwrap_or(f64::NAN);
            let position = [0.0, 1.0, 2.0].map(|axis| at(info.positions, vertex * 3.0 + axis));
            self.vertex.extend(position.map(float));
            if info.weights.is_some() {
                push(&mut self.weights, &face.weights, i, f32::NAN);
                push(&mut self.weight_indices, &face.weight_indices, i, 0);
            }
            if info.color.is_some() {
                push(&mut self.colors, &face.colors, i, f32::NAN);
            }
            if info.normal.is_some() {
                push(&mut self.normal, &face.normals, i, f32::NAN);
            }
            self.material_index.extend(material_index);
            for (to, from) in self.uvs.iter_mut().zip(&face.uvs) {
                push(to, from, i, f32::NAN);
            }
        }
    }
}

/// `getNormalTangentAndBitangent()` and the earcut of an n-gon, flattened
/// along its Newell normal.
fn triangulate(positions: &[f64], vertices: &[f64]) -> Vec<[usize; 3]> {
    let coordinate = |v: f64, axis: f64| at(positions, v * 3.0 + axis).unwrap_or(0.0);
    let point = |&v: &f64| Vector3::new(coordinate(v, 0.0), coordinate(v, 1.0), coordinate(v, 2.0));
    let points: Vec<_> = vertices.iter().map(point).collect();
    let mut normal = Vector3::default();
    for (i, current) in points.iter().enumerate() {
        let next = &points[(i + 1) % points.len()];
        normal.x += (current.y - next.y) * (current.z + next.z);
        normal.y += (current.z - next.z) * (current.x + next.x);
        normal.z += (current.x - next.x) * (current.y + next.y);
    }
    normal.normalize();
    // Far from parallel to the normal.
    let up = if normal.z.abs() > 0.5 {
        Vector3::new(0.0, 1.0, 0.0)
    } else {
        Vector3::new(0.0, 0.0, 1.0)
    };
    let tangent = up.crossed(&normal).normalized();
    let bitangent = normal.crossed(&tangent).normalized();
    let flatten = |v: &Vector3| Vector2::new(v.dot(&tangent), v.dot(&bitangent));
    let mut contour = points.iter().map(flatten).collect();
    triangulate_shape(&mut contour, &mut [])
}

/// `genGeometry( geoNode, skeleton, morphTargets, preTransform )`, without the
/// morph targets.
fn geometry(info: &Info, buffers: Buffers, transform: &Matrix4) -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    let mut position = BufferAttribute::new(buffers.vertex, 3);
    position.apply_matrix4(transform);
    geometry.set_attribute("position", position);
    if !buffers.colors.is_empty() {
        geometry.set_attribute("color", BufferAttribute::new(buffers.colors, 3));
    }
    if info.weights.is_some() {
        let indices = BufferAttribute::uint16(buffers.weight_indices, 4, false);
        geometry.set_attribute("skinIndex", indices);
        geometry.set_attribute("skinWeight", BufferAttribute::new(buffers.weights, 4));
    }
    if !buffers.normal.is_empty() {
        let mut matrix = Matrix3::default();
        matrix.get_normal_matrix(transform);
        let mut normal = BufferAttribute::new(buffers.normal, 3);
        normal.apply_normal_matrix(&matrix);
        geometry.set_attribute("normal", normal);
    }
    for (i, uvs) in buffers.uvs.into_iter().enumerate() {
        let name = if i == 0 {
            "uv".into()
        } else {
            format!("uv{i}")
        };
        geometry.set_attribute(&name, BufferAttribute::new(uvs, 2));
    }
    if info.material.as_ref().is_some_and(|m| !m.is_all_same()) {
        add_groups(&mut geometry, &buffers.material_index);
    }
    geometry
}

/// A group for each run of corners with one material.
fn add_groups(geometry: &mut BufferGeometry, material_index: &[Option<f64>]) {
    // No material has the index of a corner without one.
    let index = |index: Option<f64>| index.map_or(usize::MAX, |index| index as usize);
    let mut start = 0;
    for run in material_index.chunk_by(|a, b| a == b) {
        geometry.add_group(start, run.len(), index(run[0]));
        start += run.len();
    }
    if material_index.is_empty() {
        geometry.add_group(0, 0, index(None));
    }
}

/// `parseNurbsGeometry( geoNode )`.
fn nurbs(node: &Node) -> Result<BufferGeometry, Error> {
    let order = node.field_key("Order").map_or(f64::NAN, |o| parse_int(&o));
    if order.is_nan() || order < 1.0 {
        return Err(error("Invalid Order given for a NURBS curve"));
    }
    let degree = order as usize - 1;
    let knots = node.numbers("KnotVector")?;
    let point = |p: &[f64]| {
        let value = |i: usize| p.get(i).copied().unwrap_or(f64::NAN);
        Vector4::new(value(0), value(1), value(2), value(3))
    };
    let points = node.numbers("Points")?.chunks(4);
    let mut control_points: Vec<_> = points.map(point).collect();
    let mut range = None;
    match node.text("Form") {
        Some("Closed") => control_points.extend(control_points.first().copied()),
        Some("Periodic") => {
            // `endKnot || knots.length - 1`, and so for the start.
            let last = knots.len().saturating_sub(1);
            let end = last.checked_sub(degree).filter(|&end| end != 0);
            range = Some((degree, end.unwrap_or(last)));
            for i in 0..degree {
                control_points.extend(control_points.get(i).copied());
            }
        }
        _ => {}
    }
    let divisions = control_points.len() * 12;
    let curve = NurbsCurve {
        degree,
        knots,
        control_points,
        range,
    };
    let points = curve.points(divisions);
    let points = points.ok_or_else(|| error("A NURBS curve is incomplete"))?;
    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(&points);
    Ok(geometry)
}
