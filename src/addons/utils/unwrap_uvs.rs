//! Port of `three.js/examples/jsm/utils/unwrapUVs.js`.
//!
//! `tests/addons_unwrap_uvs.rs` compares the output with three's own, run
//! under node by `tools/unwrap_uvs_reference.mjs`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::buffer_geometry_utils::remap_attribute;
use crate::addons::libs::{potpack, PotpackBox};
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::math::Vector3;
use crate::objects::Payload;

/// `options.mode` of [`unwrap_uvs`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnwrapMode {
    /// `'lightmap'` — planar projection, a stretch of at most 1.5.
    #[default]
    Lightmap,
    /// `'normal'` — larger charts over curved surfaces, flattened with least
    /// squares conformal maps; a stretch of at most 2.
    Normal,
}

/// The options of [`unwrap_uvs`], with three's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct UnwrapUvsOptions {
    /// Output attribute: `uv`, `uv1`, `uv2`, `uv3`. `uv1` by default.
    pub attribute: String,
    /// How charts are grown and flattened.
    pub mode: UnwrapMode,
    /// Square atlas size in pixels, at least 4. 1024 by default.
    pub resolution: u32,
    /// Gutter in pixels, not negative; `2 * padding + 1` must be less than the
    /// resolution. 4 by default.
    pub padding: f64,
    /// Common world density; zero, the default, fits the atlas.
    pub texels_per_unit: f64,
    /// Cut discontinuities in the existing `uv`. `None` is three's
    /// `undefined`: only in [`UnwrapMode::Normal`].
    pub respect_uv_seams: Option<bool>,
    /// Preserve valid authored UV charts before trying LSCM.
    pub use_input_uvs: bool,
}

impl Default for UnwrapUvsOptions {
    fn default() -> Self {
        Self {
            attribute: "uv1".to_string(),
            mode: UnwrapMode::Lightmap,
            resolution: 1024,
            padding: 4.0,
            texels_per_unit: 0.0,
            respect_uv_seams: None,
            use_input_uvs: false,
        }
    }
}

/// Where a chart is in the atlas, gutter included, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnwrapChart {
    /// The left edge.
    pub x: f64,
    /// The top edge.
    pub y: f64,
    /// The width.
    pub width: f64,
    /// The height.
    pub height: f64,
}

/// What became of one mesh.
#[derive(Clone)]
pub struct UnwrapUvsMesh {
    /// The mesh, which now has its new geometry.
    pub mesh: ObjectRef,
    /// The vertex of the old geometry each vertex of the new one copies.
    pub source_vertices: Vec<u32>,
    /// The chart of each face, -1 for an excluded one.
    pub face_charts: Vec<i32>,
}

/// Counts of what may look bad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnwrapWarnings {
    /// Faces without a place in the atlas.
    pub excluded_faces: usize,
    /// Faces under 0.01 atlas pixels squared.
    pub tiny_faces: usize,
    /// Charts of one triangle, which signal fragmentation.
    pub single_triangle_charts: usize,
}

/// What [`unwrap_uvs`] returns.
#[derive(Clone)]
pub struct UnwrapUvsResult {
    /// The attribute written.
    pub attribute: String,
    /// The atlas size.
    pub resolution: u32,
    /// The gutter.
    pub padding: f64,
    /// The density the charts were packed at.
    pub texels_per_unit: f64,
    /// The charts' places.
    pub charts: Vec<UnwrapChart>,
    /// The meshes, in traversal order.
    pub meshes: Vec<UnwrapUvsMesh>,
    /// The warning counts.
    pub warnings: UnwrapWarnings,
}

/// `settings`: the options, resolved, and the limits that go with them.
#[derive(Clone, Copy)]
struct Settings<'a> {
    attribute: &'a str,
    mode: UnwrapMode,
    resolution: f64,
    padding: f64,
    texels_per_unit: f64,
    respect_uv_seams: bool,
    use_input_uvs: bool,
    max_stretch: f64,
    max_area_ratio: f64,
}

struct Face {
    vertices: [usize; 3],
    welds: [usize; 3],
    normal: Vector3,
    area: f64,
    ignored: bool,
    neighbors: Vec<usize>,
}

/// What identifies a vertex to the solver: its weld and, where UV seams are
/// cuts, its `uv` as [`number_key`]s.
type VertexKey = (usize, u64, u64);

struct Record {
    mesh: ObjectRef,
    original: Rc<BufferGeometry>,
    points: Vec<Vector3>,
    faces: Vec<Face>,
    vertex_keys: Vec<VertexKey>,
    face_charts: Vec<i32>,
    source_vertices: Vec<u32>,
}

type Point = [f64; 2];
type Triangle = [usize; 3];

struct Chart {
    record: usize,
    faces: Vec<usize>,
    vertex_map: HashMap<VertexKey, usize>,
    uv: Vec<Point>,
    world_area: f64,
    width: f64,
    height: f64,
    positions: Vec<Vector3>,
    triangles: Vec<Triangle>,
    place: PotpackBox,
    output_uv: Vec<Point>,
    dropped: HashSet<usize>,
}

/// Generates a unique UV atlas for the meshes in a hierarchy, measured in
/// world space. Each mesh receives a new geometry. Skinned and morphed meshes
/// are unwrapped in their current pose. `InstancedMesh` and `BatchedMesh` are
/// skipped with a warning. Excluded faces collapse onto the UV of a
/// neighboring chart vertex, or (0, 0) if isolated, and get a
/// [`face_charts`](UnwrapUvsMesh::face_charts) entry of -1.
///
/// `None` if the charts do not fit, and the meshes are then left unchanged.
/// Charts that fail `f32` validation are split and repacked; single faces that
/// still fail are excluded.
///
/// # Panics
///
/// Where three throws: on a mesh without a `position` attribute, and on a
/// geometry whose index or vertex count is not a multiple of three.
pub fn unwrap_uvs(root: &ObjectRef, options: &UnwrapUvsOptions) -> Option<UnwrapUvsResult> {
    let normal_mode = options.mode == UnwrapMode::Normal;
    let settings = Settings {
        attribute: &options.attribute,
        mode: options.mode,
        resolution: f64::from(options.resolution),
        padding: options.padding,
        texels_per_unit: options.texels_per_unit,
        respect_uv_seams: options.respect_uv_seams.unwrap_or(normal_mode),
        use_input_uvs: options.use_input_uvs,
        max_stretch: if normal_mode { 2.0 } else { 1.5 },
        max_area_ratio: 2.0,
    };
    root.update_world_matrix(true, true);

    let mut meshes = Vec::new();
    root.traverse(&mut |object| match &object.borrow().payload {
        Payload::Mesh(_) | Payload::SkinnedMesh(_) => meshes.push(object.clone()),
        Payload::InstancedMesh(_) | Payload::BatchedMesh(_) => eprintln!(
            "THREE.unwrapUVs(): InstancedMesh and BatchedMesh are not supported. Skipping mesh."
        ),
        _ => {}
    });
    let mut records: Vec<Record> = meshes
        .into_iter()
        .map(|mesh| read_mesh(mesh, &settings))
        .collect();

    let mut charts = Vec::new();
    for record in 0..records.len() {
        for faces in grow_charts(&records[record], &settings) {
            parameterize(&mut records, record, faces, &settings, &mut charts);
        }
    }

    let density = loop {
        let density = pack_charts(&mut charts, &settings)?;

        let mut failed = Vec::new();
        for i in (0..charts.len()).rev() {
            if !validate_float32_chart(&mut charts[i], &records, &settings, density) {
                failed.push(charts.remove(i));
            }
        }

        if failed.is_empty() {
            break density;
        }

        // f32 rounding broke these charts at this density; split them and
        // repack.
        for chart in failed {
            split_faces(
                &mut records,
                chart.record,
                &chart.faces,
                &settings,
                &mut charts,
            );
        }
    };

    charts.retain(|chart| chart.dropped.len() != chart.faces.len());

    for (i, chart) in charts.iter().enumerate() {
        for (t, &face) in chart.faces.iter().enumerate() {
            if !chart.dropped.contains(&t) {
                records[chart.record].face_charts[face] = i as i32;
            }
        }
    }

    for record in &mut records {
        let geometry = rebuild_geometry(record, &charts, &settings);
        if let Some(mesh) = record.mesh.borrow_mut().mesh_mut() {
            mesh.geometry = Rc::new(geometry);
        }
    }

    let tiny_faces = charts
        .iter()
        .flat_map(|chart| {
            chart
                .triangles
                .iter()
                .enumerate()
                .filter(|(t, _)| !chart.dropped.contains(t))
                .map(|(_, triangle)| cross2(corners(&chart.output_uv, triangle)).abs())
        })
        .filter(|cross| cross * settings.resolution.powi(2) / 2.0 < 0.01)
        .count();

    let warnings = UnwrapWarnings {
        excluded_faces: records
            .iter()
            .flat_map(|record| &record.face_charts)
            .filter(|&&chart| chart == -1)
            .count(),
        tiny_faces,
        single_triangle_charts: charts.iter().filter(|chart| chart.faces.len() == 1).count(),
    };

    Some(UnwrapUvsResult {
        attribute: options.attribute.clone(),
        resolution: options.resolution,
        padding: options.padding,
        texels_per_unit: density,
        charts: charts
            .iter()
            .map(|chart| UnwrapChart {
                x: chart.place.x,
                y: chart.place.y,
                width: chart.place.w,
                height: chart.place.h,
            })
            .collect(),
        meshes: records
            .into_iter()
            .map(|record| UnwrapUvsMesh {
                mesh: record.mesh,
                source_vertices: record.source_vertices,
                face_charts: record.face_charts,
            })
            .collect(),
        warnings,
    })
}

/// A number as a key: two are the same exactly when JavaScript prints them the
/// same, which for `-0` is as `0`.
fn number_key(value: f64) -> u64 {
    if value.is_nan() {
        f64::NAN.to_bits()
    } else {
        (value + 0.0).to_bits()
    }
}

/// One side of an edge: face `f`'s from its corner `j` to the next, as welds.
struct HalfEdge {
    f: usize,
    j: usize,
    a: usize,
    b: usize,
}

fn read_mesh(mesh: ObjectRef, settings: &Settings) -> Record {
    mesh.update_matrix_world(true); // Also refresh SkinnedMesh.bindMatrixInverse.
    let skeleton = mesh
        .borrow()
        .skinned_mesh()
        .and_then(|skin| skin.skeleton.clone());
    if let Some(skeleton) = skeleton {
        for bone in &skeleton.borrow().bones {
            bone.update_world_matrix(true, false);
        }
    }

    let object = mesh.borrow();
    let geometry = object
        .mesh()
        .expect("only meshes are unwrapped")
        .geometry
        .clone();
    let position = geometry
        .position()
        .expect("THREE.unwrapUVs(): a mesh needs a position attribute");
    let index = geometry.index.as_ref();
    let count = index.map_or(position.count(), |index| index.count());
    assert!(
        count.is_multiple_of(3),
        "THREE.unwrapUVs(): the geometry is not made of triangles"
    );
    let mut points = Vec::with_capacity(position.count());
    let mut welds = Vec::with_capacity(position.count());
    let mut unique = HashMap::new();
    for i in 0..position.count() {
        // Exact positional welding only, for topology; output attributes keep
        // original identity.
        let key = [position.get_x(i), position.get_y(i), position.get_z(i)].map(number_key);
        let next = unique.len();
        welds.push(*unique.entry(key).or_insert(next));
        let mut point = match object.skinned_mesh() {
            Some(skin) => skin.get_vertex_position(i),
            None => object
                .mesh()
                .expect("only meshes are unwrapped")
                .get_vertex_position(i),
        };
        point.apply_matrix4(&object.matrix_world);
        points.push(point);
    }

    let face_count = count / 3;
    let mut materials = vec![0; face_count];
    for group in &geometry.groups {
        // `fill()` truncates and clamps its bounds; a count may be Infinity
        let start = (group.start / 3).min(face_count);
        let end = (group.start.saturating_add(group.count) / 3).min(face_count);
        if start < end {
            materials[start..end].fill(group.material_index);
        }
    }

    let mut faces: Vec<Face> = Vec::with_capacity(face_count);
    // the edges in the order they are first met, as a JavaScript Map has them
    let mut edges: Vec<Vec<HalfEdge>> = Vec::new();
    let mut edge_index = HashMap::new();
    for f in 0..face_count {
        let vertices = [0, 1, 2].map(|j| index.map_or(f * 3 + j, |index| index.get_x(f * 3 + j)));
        let [a, b, c] = vertices.map(|v| points[v]);
        let mut normal = sub(&b, &a);
        normal.cross(&sub(&c, &a));
        let area = normal.length() * 0.5;
        let longest = a
            .distance_to_squared(&b)
            .max(b.distance_to_squared(&c))
            .max(c.distance_to_squared(&a));
        // slivers beyond f32 precision are excluded from the atlas, and so is
        // an area that is not a number
        let ignored = area.is_nan() || area <= longest * 1e-6;
        let welds = vertices.map(|v| welds[v]);
        faces.push(Face {
            vertices,
            welds,
            normal: normal.normalized(),
            area,
            ignored,
            neighbors: Vec::new(),
        });
        if ignored {
            continue;
        }

        for j in 0..3 {
            let (a, b) = (welds[j], welds[(j + 1) % 3]);
            let slot = *edge_index.entry((a.min(b), a.max(b))).or_insert_with(|| {
                edges.push(Vec::new());
                edges.len() - 1
            });
            edges[slot].push(HalfEdge { f, j, a, b });
        }
    }

    // `uv`, where its discontinuities are cuts
    let seams = geometry
        .uv()
        .filter(|_| settings.respect_uv_seams || settings.use_input_uvs);
    for edge in &edges {
        // Pair opposite half-edges by closest normal, so duplicated
        // double-sided shells (four faces per edge) join each side separately
        // instead of becoming all seams.
        let mut used = vec![false; edge.len()];
        for (i, x) in edge.iter().enumerate() {
            if used[i] {
                continue;
            }
            let mut best = None;
            let mut best_dot = f64::NEG_INFINITY;
            for (k, y) in edge.iter().enumerate() {
                if used[k] || y.a != x.b || y.b != x.a || materials[x.f] != materials[y.f] {
                    continue;
                }
                let dot = faces[x.f].normal.dot(&faces[y.f].normal);
                if dot > best_dot {
                    best = Some(k);
                    best_dot = dot;
                }
            }
            let Some(best) = best else { continue };
            used[i] = true;
            used[best] = true;

            let y = &edge[best];
            if let Some(uv) = seams {
                let (xv, yv) = (faces[x.f].vertices, faces[y.f].vertices);
                if !equal_uv(uv, xv[x.j], yv[(y.j + 1) % 3])
                    || !equal_uv(uv, xv[(x.j + 1) % 3], yv[y.j])
                {
                    continue;
                }
            }

            faces[x.f].neighbors.push(y.f);
            faces[y.f].neighbors.push(x.f);
        }
    }

    // UV discontinuities can be cuts inside a connected chart (e.g. a slit
    // cylinder). Keep the two coincident seam endpoints distinct in the solver.
    let vertex_keys = welds
        .iter()
        .enumerate()
        .map(|(i, &weld)| match seams {
            Some(uv) => (weld, number_key(uv.get_x(i)), number_key(uv.get_y(i))),
            None => (weld, 0, 0),
        })
        .collect();
    drop(object);

    Record {
        mesh,
        original: geometry,
        points,
        face_charts: vec![-1; faces.len()],
        faces,
        vertex_keys,
        source_vertices: Vec::new(),
    }
}

fn sub(a: &Vector3, b: &Vector3) -> Vector3 {
    let mut result = *a;
    result.sub(b);
    result
}

fn equal_uv(uv: &BufferAttribute, a: usize, b: usize) -> bool {
    uv.get_x(a) == uv.get_x(b) && uv.get_y(a) == uv.get_y(b)
}

fn grow_charts(record: &Record, settings: &Settings) -> Vec<Vec<usize>> {
    let mut assigned = vec![false; record.faces.len()];
    let mut charts = Vec::new();
    // Lightmap charts use planar projection; keep the costlier LSCM charts
    // smaller.
    let limit = match settings.mode {
        UnwrapMode::Lightmap => 8192,
        UnwrapMode::Normal => 2048,
    };
    // Wider normal cones in normal mode give LSCM useful curved patches to
    // solve.
    let cosine = if settings.use_input_uvs && record.original.uv().is_some() {
        -1.0
    } else if settings.mode == UnwrapMode::Normal {
        0.35
    } else {
        1.0 / settings.max_stretch
    };
    for seed in 0..assigned.len() {
        if assigned[seed] || record.faces[seed].ignored {
            continue;
        }
        let normal = record.faces[seed].normal;
        let mut faces = vec![seed];
        assigned[seed] = true;
        let mut i = 0;
        while i < faces.len() && faces.len() < limit {
            for &neighbor in &record.faces[faces[i]].neighbors {
                if assigned[neighbor] || record.faces[neighbor].normal.dot(&normal) < cosine {
                    continue;
                }
                assigned[neighbor] = true;
                faces.push(neighbor);
                if faces.len() == limit {
                    break;
                }
            }
            i += 1;
        }

        charts.push(faces);
    }

    charts
}

fn parameterize(
    records: &mut [Record],
    record_index: usize,
    faces: Vec<usize>,
    settings: &Settings,
    charts: &mut Vec<Chart>,
) {
    let record = &records[record_index];
    let mut normal = Vector3::ZERO;
    for &f in &faces {
        normal.add_scaled_vector(&record.faces[f].normal, record.faces[f].area);
    }
    normal.normalize();
    let axis = if normal.x.abs() < 0.8 {
        Vector3::new(1.0, 0.0, 0.0)
    } else {
        Vector3::new(0.0, 1.0, 0.0)
    };
    let u = axis.crossed(&normal).normalized();
    let v = normal.crossed(&u);
    let mut vertex_map = HashMap::new();
    let mut positions: Vec<Vector3> = Vec::new();
    let mut uv: Vec<Point> = Vec::new();
    let mut triangles: Vec<Triangle> = Vec::with_capacity(faces.len());
    let use_input = record.original.uv().filter(|_| settings.use_input_uvs);
    let origin = record.points[record.faces[faces[0]].vertices[0]];
    let mut world_area = 0.0;
    for &f in &faces {
        let face = &record.faces[f];
        world_area += face.area;
        triangles.push(face.vertices.map(|vertex| {
            *vertex_map
                .entry(record.vertex_keys[vertex])
                .or_insert_with(|| {
                    let p = sub(&record.points[vertex], &origin);
                    positions.push(p);
                    uv.push(match use_input {
                        Some(input) => [input.get_x(vertex), input.get_y(vertex)],
                        None => [p.dot(&u), p.dot(&v)],
                    });
                    positions.len() - 1
                })
        }));
    }

    let use_input = use_input.is_some();
    if use_input
        && triangles
            .iter()
            .fold(0.0, |sum, tri| sum + cross2(corners(&uv, tri)))
            < 0.0
    {
        for p in &mut uv {
            p[1] = -p[1];
        }
    }

    let initial_quality = check_chart(&positions, &triangles, &uv, world_area, settings);
    let mut quality = initial_quality;
    let mut candidate = None;
    if settings.mode == UnwrapMode::Normal
        && faces.len() > 1
        && !initial_quality.is_some_and(|initial| use_input || initial.max_stretch < 1.000001)
    {
        if let Some(conformal) = solve_lscm(&positions, &triangles, &uv) {
            let conformal_quality =
                check_chart(&positions, &triangles, &conformal, world_area, settings);
            if conformal_quality.is_some() {
                candidate = Some(conformal);
                quality = conformal_quality;
            }
        }
    }
    let mut candidate = candidate.unwrap_or(uv);

    let Some(quality) = quality else {
        if use_input && (settings.mode == UnwrapMode::Lightmap || faces.len() == 1) {
            // Reproject a rejected lightmap island before splitting its
            // authored UVs into one chart per triangle. Normal mode already
            // tries LSCM above.
            let settings = Settings {
                use_input_uvs: false,
                ..*settings
            };
            parameterize(records, record_index, faces, &settings, charts);
        } else if faces.len() == 1 {
            records[record_index].faces[faces[0]].ignored = true;
        } else {
            split_faces(records, record_index, &faces, settings, charts);
        }
        return;
    };

    let scale = (world_area / quality.area).sqrt();
    for p in &mut candidate {
        p[0] *= scale;
        p[1] *= scale;
    }

    // Principal-axis alignment reduces rectangle waste without reflection.
    align_chart(&mut candidate);
    let bounds = Bounds::of(&candidate);
    for p in &mut candidate {
        p[0] -= bounds.min[0];
        p[1] -= bounds.min[1];
    }

    charts.push(Chart {
        record: record_index,
        faces,
        vertex_map,
        uv: candidate,
        world_area,
        width: bounds.width(),
        height: bounds.height(),
        positions,
        triangles,
        place: PotpackBox::default(),
        output_uv: Vec::new(),
        dropped: HashSet::new(),
    });
}

fn split_faces(
    records: &mut [Record],
    record: usize,
    faces: &[usize],
    settings: &Settings,
    charts: &mut Vec<Chart>,
) {
    let (first, second) = faces.split_at(faces.len() / 2);
    for subset in [first, second] {
        for component in connected_components(&records[record], subset) {
            parameterize(records, record, component, settings, charts);
        }
    }
}

fn connected_components(record: &Record, faces: &[usize]) -> Vec<Vec<usize>> {
    let mut remaining: HashSet<usize> = faces.iter().copied().collect();
    let mut components = Vec::new();
    for &seed in faces {
        if !remaining.remove(&seed) {
            continue;
        }
        let mut component = vec![seed];
        let mut i = 0;
        while i < component.len() {
            for &neighbor in &record.faces[component[i]].neighbors {
                if remaining.remove(&neighbor) {
                    component.push(neighbor);
                }
            }
            i += 1;
        }

        components.push(component);
    }

    components
}

#[derive(Clone, Copy)]
struct Quality {
    area: f64,
    max_stretch: f64,
}

/// The chart's quality, or `None` if it breaks a limit: a reversed face, too
/// much stretch, too uneven a density, or faces that overlap.
fn check_chart(
    positions: &[Vector3],
    triangles: &[Triangle],
    uv: &[Point],
    world_area: f64,
    settings: &Settings,
) -> Option<Quality> {
    if uv.iter().any(|p| !(p[0] + p[1]).is_finite()) {
        return None;
    }
    let mut area = 0.0;
    let mut max_stretch = 1.0_f64;
    let mut min_ratio = f64::INFINITY;
    let mut max_ratio = 0.0_f64;
    for tri in triangles {
        let TriangleFrame {
            length,
            x,
            y,
            cross,
        } = triangle_frame(positions, tri);
        let [p, q, r] = corners(uv, tri);
        let determinant = cross2([p, q, r]);
        if determinant.is_nan() || determinant <= 0.0 {
            return None;
        }
        area += determinant * 0.5;
        let ux = (q[0] - p[0]) / length;
        let vx = (q[1] - p[1]) / length;
        let uy = (r[0] - p[0] - ux * x) / y;
        let vy = (r[1] - p[1] - vx * x) / y;
        let aa = ux * ux + vx * vx;
        let bb = uy * uy + vy * vy;
        let cc = ux * uy + vx * vy;
        let trace = aa + bb;
        let difference = aa - bb;
        let delta = (difference * difference + 4.0 * cc * cc).sqrt();
        // Use determinant for the small eigenvalue to avoid subtractive
        // cancellation.
        let largest = (trace + delta) * 0.5;
        let jacobian_det = determinant / cross;
        let stretch = largest / jacobian_det;
        if !stretch.is_finite() || stretch > settings.max_stretch * (1.0 + 1e-8) {
            return None;
        }
        max_stretch = max_stretch.max(stretch);
        min_ratio = min_ratio.min(jacobian_det);
        max_ratio = max_ratio.max(jacobian_det);
    }

    let mean = area / world_area;
    if min_ratio / mean < 1.0 / settings.max_area_ratio - 1e-8
        || max_ratio / mean > settings.max_area_ratio + 1e-8
    {
        return None;
    }
    if has_overlap(uv, triangles) {
        return None;
    }
    Some(Quality { area, max_stretch })
}

fn corners(uv: &[Point], triangle: &Triangle) -> [Point; 3] {
    triangle.map(|i| uv[i])
}

fn cross2([a, b, c]: [Point; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// `getBounds()`'s `Box2`.
#[derive(Clone, Copy)]
struct Bounds {
    min: Point,
    max: Point,
}

impl Bounds {
    fn of(points: &[Point]) -> Self {
        let mut bounds = Self {
            min: [f64::INFINITY; 2],
            max: [f64::NEG_INFINITY; 2],
        };
        for p in points {
            bounds.min = [bounds.min[0].min(p[0]), bounds.min[1].min(p[1])];
            bounds.max = [bounds.max[0].max(p[0]), bounds.max[1].max(p[1])];
        }
        bounds
    }

    fn width(&self) -> f64 {
        self.max[0] - self.min[0]
    }

    fn height(&self) -> f64 {
        self.max[1] - self.min[1]
    }
}

fn has_overlap(uv: &[Point], triangles: &[Triangle]) -> bool {
    let bounds = Bounds::of(uv);
    let extent = bounds.width().max(bounds.height());
    let cell_size = extent / (triangles.len() as f64).sqrt().max(1.0);
    let epsilon = extent * 1e-10;
    let mut cells: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    let cell_of = |value: f64, axis: usize| ((value - bounds.min[axis]) / cell_size).floor() as i64;
    for (i, triangle) in triangles.iter().enumerate() {
        let points = corners(uv, triangle);
        let own = Bounds::of(&points);
        for x in cell_of(own.min[0], 0)..=cell_of(own.max[0], 0) {
            for y in cell_of(own.min[1], 1)..=cell_of(own.max[1], 1) {
                let cell = cells.entry([x, y]).or_default();
                // three skips the pairs it met in another cell; the test is
                // pure, so repeating one changes nothing
                if cell
                    .iter()
                    .any(|&other| overlap_sat(&points, &corners(uv, &triangles[other]), epsilon))
                {
                    return true;
                }

                cell.push(i);
            }
        }
    }

    false
}

/// Strict interior intersection: shared edges and vertices are allowed.
fn overlap_sat(a: &[Point; 3], b: &[Point; 3], epsilon: f64) -> bool {
    for tri in [a, b] {
        for j in 0..3 {
            let (p, q) = (tri[j], tri[(j + 1) % 3]);
            let nx = p[1] - q[1];
            let ny = q[0] - p[0];
            let (mut min_a, mut max_a) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut min_b, mut max_b) = (f64::INFINITY, f64::NEG_INFINITY);
            for k in 0..3 {
                let da = a[k][0] * nx + a[k][1] * ny;
                let db = b[k][0] * nx + b[k][1] * ny;
                min_a = min_a.min(da);
                max_a = max_a.max(da);
                min_b = min_b.min(db);
                max_b = max_b.max(db);
            }

            if max_a.min(max_b) - min_a.max(min_b) <= epsilon * (nx * nx + ny * ny).sqrt() {
                return false;
            }
        }
    }

    true
}

fn align_chart(uv: &mut Vec<Point>) {
    let (mut x, mut y) = (0.0, 0.0);
    for p in uv.iter() {
        x += p[0];
        y += p[1];
    }

    x /= uv.len() as f64;
    y /= uv.len() as f64;
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for p in uv.iter() {
        xx += (p[0] - x).powi(2);
        yy += (p[1] - y).powi(2);
        xy += (p[0] - x) * (p[1] - y);
    }

    let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
    let (sine, cosine) = (angle.sin(), angle.cos());
    let rotated: Vec<Point> = uv
        .iter()
        .map(|p| [cosine * p[0] + sine * p[1], -sine * p[0] + cosine * p[1]])
        .collect();
    let (a, b) = (Bounds::of(uv), Bounds::of(&rotated));
    if b.width() * b.height() < a.width() * a.height() {
        *uv = rotated;
    }
}

/// Places the charts and returns their density, or `None` if they do not fit.
fn pack_charts(charts: &mut [Chart], settings: &Settings) -> Option<f64> {
    if charts.is_empty() {
        return Some(0.0);
    }
    // Half a pixel beyond the requested gutter protects the texel-center
    // boundary.
    let border = settings.padding + 0.5;
    let pack = |density: f64| {
        let mut boxes: Vec<PotpackBox> = charts
            .iter()
            .enumerate()
            .map(|(index, chart)| PotpackBox {
                w: (chart.width * density + border * 2.0).ceil().max(1.0),
                h: (chart.height * density + border * 2.0).ceil().max(1.0),
                index,
                ..PotpackBox::default()
            })
            .collect();
        let result = potpack(&mut boxes);
        if (result.w > settings.resolution || result.h > settings.resolution)
            && !pack_shelves(&mut boxes, settings.resolution)
        {
            return None;
        }
        Some(boxes)
    };

    let mut density = settings.texels_per_unit;
    let mut boxes = if density > 0.0 { pack(density) } else { None };
    if density > 0.0 && boxes.is_none() {
        eprintln!(
            "THREE.unwrapUVs(): Charts do not fit at the requested texelsPerUnit. \
             Fitting the atlas instead."
        );
    }

    if boxes.is_none() {
        let area = charts
            .iter()
            .fold(0.0, |sum, chart| sum + chart.width * chart.height);
        let mut low = 0.0;
        let mut high = settings.resolution / area.sqrt();
        for _ in 0..24 {
            let middle = (low + high) * 0.5;
            if let Some(trial) = pack(middle) {
                low = middle;
                boxes = Some(trial);
            } else {
                high = middle;
            }
        }

        density = low;
    }

    let Some(boxes) = boxes else {
        eprintln!(
            "THREE.unwrapUVs(): Charts do not fit the atlas. Increase the resolution, \
             reduce the padding or partition the hierarchy."
        );
        return None;
    };

    for place in boxes {
        charts[place.index].place = place;
    }
    Some(density)
}

/// A fixed-width fallback avoids potpack's unconstrained container-width
/// heuristic. Whether the boxes fit.
fn pack_shelves(boxes: &mut [PotpackBox], resolution: f64) -> bool {
    struct Shelf {
        x: f64,
        y: f64,
        h: f64,
    }

    let mut shelves: Vec<Shelf> = Vec::new();
    let mut height = 0.0;
    for b in boxes {
        if b.w > resolution || b.h > resolution {
            return false;
        }
        let mut best: Option<usize> = None;
        for (i, shelf) in shelves.iter().enumerate() {
            if shelf.h >= b.h
                && shelf.x + b.w <= resolution
                && best.is_none_or(|best| shelf.x > shelves[best].x)
            {
                best = Some(i);
            }
        }

        let best = match best {
            Some(best) => best,
            None => {
                if height + b.h > resolution {
                    return false;
                }
                shelves.push(Shelf {
                    x: 0.0,
                    y: height,
                    h: b.h,
                });
                height += b.h;
                shelves.len() - 1
            }
        };

        let shelf = &mut shelves[best];
        b.x = shelf.x;
        b.y = shelf.y;
        shelf.x += b.w;
    }

    true
}

/// Writes the chart's `output_uv` and `dropped`. Whether it can stay as it is;
/// otherwise it needs a split.
fn validate_float32_chart(
    chart: &mut Chart,
    records: &[Record],
    settings: &Settings,
    density: f64,
) -> bool {
    let border = settings.padding + 0.5;
    let fround = |value: f64| f64::from(value as f32);
    let place = chart.place;
    chart.output_uv = chart
        .uv
        .iter()
        .map(|p| {
            [
                fround((place.x + border + p[0] * density) / settings.resolution),
                fround((place.y + border + p[1] * density) / settings.resolution),
            ]
        })
        .collect();
    // Validate the coordinates the GPU actually receives, not just the solver's
    // doubles. Slivers can collapse or reverse after atlas translation/rounding.
    let limits = Settings {
        max_stretch: settings.max_stretch * (1.0 + 5e-4),
        max_area_ratio: settings.max_area_ratio * (1.0 + 5e-4),
        ..*settings
    };
    // Drops are recomputed on every pass, so a repack at another density can
    // restore them.
    chart.dropped.clear();
    let check = |triangles: &[Triangle], world_area: f64| {
        check_chart(
            &chart.positions,
            triangles,
            &chart.output_uv,
            world_area,
            &limits,
        )
        .is_some()
    };
    if check(&chart.triangles, chart.world_area) {
        return true;
    }

    // Drop failing single faces and subtexel faces; anything else needs a
    // split.
    let mut triangles = Vec::new();
    let mut world_area = chart.world_area;
    let mut dropped = HashSet::new();
    for (i, triangle) in chart.triangles.iter().enumerate() {
        let area = records[chart.record].faces[chart.faces[i]].area;
        if chart.triangles.len() == 1
            || area * density * density < 1.0 && !check(std::slice::from_ref(triangle), area)
        {
            dropped.insert(i);
            world_area -= area;
        } else {
            triangles.push(*triangle);
        }
    }

    let valid = triangles.is_empty() || check(&triangles, world_area);
    chart.dropped = dropped;
    valid
}

fn rebuild_geometry(record: &mut Record, charts: &[Chart], settings: &Settings) -> BufferGeometry {
    let original = &record.original;
    let chart_of = |face: usize| usize::try_from(record.face_charts[face]).ok();
    let chart_uv = |chart: usize, vertex: usize| {
        let chart = &charts[chart];
        chart.output_uv[chart.vertex_map[&record.vertex_keys[vertex]]]
    };

    // Excluded faces collapse onto a welded neighbor's UV so they sample
    // adjacent lighting rather than the gutter of whichever chart sits at
    // (0, 0). Isolated ones keep (0, 0).
    let mut weld_uvs = HashMap::new();
    for (f, face) in record.faces.iter().enumerate() {
        if let Some(chart) = chart_of(f) {
            for j in 0..3 {
                weld_uvs.insert(face.welds[j], chart_uv(chart, face.vertices[j]));
            }
        }
    }

    // a new vertex is an old one in a chart, or at a fallback
    #[derive(PartialEq, Eq, Hash)]
    enum Key {
        Chart(usize, usize),
        Fallback(usize, [u64; 2]),
    }

    let mut lookup = HashMap::new();
    let mut source: Vec<u32> = Vec::new();
    let mut values: Vec<f32> = Vec::new();
    let mut indices: Vec<u32> = Vec::with_capacity(record.faces.len() * 3);
    for (f, face) in record.faces.iter().enumerate() {
        let chart = chart_of(f);
        let fallback = face
            .welds
            .iter()
            .find_map(|weld| weld_uvs.get(weld).copied())
            .unwrap_or([0.0, 0.0]);
        for vertex in face.vertices {
            let key = match chart {
                Some(chart) => Key::Chart(vertex, chart),
                None => Key::Fallback(vertex, fallback.map(number_key)),
            };
            indices.push(*lookup.entry(key).or_insert_with(|| {
                source.push(vertex as u32);
                let p = chart.map_or(fallback, |chart| chart_uv(chart, vertex));
                values.extend(p.map(|value| value as f32));
                source.len() as u32 - 1
            }));
        }
    }

    let mut geometry = BufferGeometry::new();
    let mut buffers = HashMap::new();
    geometry.morph_targets_relative = original.morph_targets_relative;
    geometry.draw_range = original.draw_range;
    geometry.groups = original.groups.clone();

    for (name, attribute) in original.attributes() {
        geometry.set_attribute(name, remap_attribute(attribute, &source, &mut buffers));
    }
    for (name, attributes) in original.morph_attributes() {
        let attributes = attributes
            .iter()
            .map(|attribute| remap_attribute(attribute, &source, &mut buffers))
            .collect();
        geometry.set_morph_attribute(name, attributes);
    }

    geometry.set_index(&indices);
    geometry.set_attribute(settings.attribute, BufferAttribute::new(values, 2));
    if settings.attribute == "uv" {
        geometry.delete_attribute("tangent");
    }
    record.source_vertices = source;
    geometry
}

/// A triangle in its own plane: `ab` is `( length, 0 )` and `ac` is `( x, y )`.
struct TriangleFrame {
    length: f64,
    x: f64,
    y: f64,
    cross: f64,
}

fn triangle_frame(positions: &[Vector3], triangle: &Triangle) -> TriangleFrame {
    let [a, b, c] = triangle.map(|i| positions[i]);
    let ab = sub(&b, &a);
    let ac = sub(&c, &a);
    let length = ab.length();
    let cross = ab.crossed(&ac).length();
    TriangleFrame {
        length,
        x: ac.dot(&ab) / length,
        y: cross / length,
        cross,
    }
}

/// Least squares conformal maps, solved with Jacobi-preconditioned conjugate
/// gradients. Two pinned vertices remove the similarity null modes. `None` on
/// failure.
fn solve_lscm(
    positions: &[Vector3],
    triangles: &[Triangle],
    initial: &[Point],
) -> Option<Vec<Point>> {
    let mut pin_a = 0;
    for i in 1..initial.len() {
        if initial[i][0] < initial[pin_a][0] {
            pin_a = i;
        }
    }

    let mut pin_b = 0;
    let mut distance = 0.0;
    for (i, p) in initial.iter().enumerate() {
        let d = (p[0] - initial[pin_a][0]).powi(2) + (p[1] - initial[pin_a][1]).powi(2);
        if d > distance {
            distance = d;
            pin_b = i;
        }
    }

    if distance == 0.0 {
        return None;
    }
    let n = positions.len() * 2;
    let mut fixed = vec![false; n];
    for pin in [pin_a, pin_b] {
        fixed[pin * 2] = true;
        fixed[pin * 2 + 1] = true;
    }

    // each row's six unknowns and their factors
    let mut rows: Vec<[(usize, f64); 6]> = Vec::with_capacity(triangles.len() * 2);
    for tri in triangles {
        let TriangleFrame { length, x, y, .. } = triangle_frame(positions, tri);
        if !(y > 0.0 && length > 0.0) {
            return None;
        }
        let weight = (length * y * 0.5).sqrt();
        let gx = [-1.0 / length, 1.0 / length, 0.0];
        let gy = [(x - length) / (length * y), -x / (length * y), 1.0 / y];
        let row = |value: &dyn Fn(usize) -> [f64; 2]| {
            std::array::from_fn(|j| (tri[j / 2] * 2 + j % 2, value(j / 2)[j % 2]))
        };
        rows.push(row(&|i| [gx[i] * weight, -gy[i] * weight]));
        rows.push(row(&|i| [gy[i] * weight, gx[i] * weight]));
    }

    let mut diagonal = vec![0.0; n];
    let mut rhs = vec![0.0; n];
    for row in &rows {
        let mut offset = 0.0;
        for &(i, value) in row {
            if fixed[i] {
                offset += value * initial[i / 2][i % 2];
            }
        }
        for &(i, value) in row {
            if !fixed[i] {
                diagonal[i] += value * value;
                rhs[i] -= value * offset;
            }
        }
    }

    let multiply = |input: &[f64], output: &mut [f64]| {
        output.fill(0.0);
        for row in &rows {
            let mut sum = 0.0;
            for &(i, value) in row {
                if !fixed[i] {
                    sum += value * input[i];
                }
            }
            for &(i, value) in row {
                if !fixed[i] {
                    output[i] += value * sum;
                }
            }
        }
    };

    let mut solution: Vec<f64> = (0..n)
        .map(|i| if fixed[i] { 0.0 } else { initial[i / 2][i % 2] })
        .collect();
    let mut product = vec![0.0; n];
    multiply(&solution, &mut product);
    let mut residual = vec![0.0; n];
    let mut direction = vec![0.0; n];
    let mut rz = 0.0;
    for i in 0..n {
        residual[i] = rhs[i] - product[i];
        direction[i] = if diagonal[i] > 0.0 {
            residual[i] / diagonal[i]
        } else {
            0.0
        };
        rz += residual[i] * direction[i];
    }

    let tolerance = rz * 1e-12;
    let mut iteration = 0;
    while iteration < n.min(300) && rz > tolerance && rz > 1e-24 {
        multiply(&direction, &mut product);
        let mut denominator = 0.0;
        for i in 0..n {
            denominator += direction[i] * product[i];
        }
        if denominator.is_nan() || denominator <= 0.0 {
            return None;
        }
        let alpha = rz / denominator;
        let mut next = 0.0;
        for i in 0..n {
            solution[i] += alpha * direction[i];
            residual[i] -= alpha * product[i];
            if diagonal[i] > 0.0 {
                next += residual[i] * residual[i] / diagonal[i];
            }
        }

        let beta = next / rz;
        for i in 0..n {
            direction[i] = if diagonal[i] > 0.0 {
                residual[i] / diagonal[i]
            } else {
                0.0
            } + beta * direction[i];
        }
        rz = next;
        iteration += 1;
    }

    Some(
        initial
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if fixed[i * 2] {
                    *p
                } else {
                    [solution[i * 2], solution[i * 2 + 1]]
                }
            })
            .collect(),
    )
}
