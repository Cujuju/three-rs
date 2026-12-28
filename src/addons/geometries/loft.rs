//! Port of `three.js/examples/jsm/geometries/LoftGeometry.js`.

use crate::addons::geometry_access::push_vector3;
use crate::core::{BufferAttribute, BufferGeometry};
use crate::extras::shape_utils::{is_clock_wise, triangulate_shape};
use crate::math::{Vector2, Vector3};

/// The `options` of [`loft_geometry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LoftGeometryOptions {
    /// Whether each section is a closed loop. Default `true`.
    pub closed: bool,
    /// Whether to fill the first section. Default `false`.
    pub cap_start: bool,
    /// Whether to fill the last section. Default `false`.
    pub cap_end: bool,
}

impl Default for LoftGeometryOptions {
    fn default() -> Self {
        Self {
            closed: true,
            cap_start: false,
            cap_end: false,
        }
    }
}

/// The buffers under construction.
#[derive(Default)]
struct Buffers {
    indices: Vec<u32>,
    vertices: Vec<f32>,
    uvs: Vec<f32>,
}

/// `new LoftGeometry( sections, options )` — a surface through a sequence of
/// cross sections with the same number of points each.
///
/// Like three.js, fewer than two sections or sections of different lengths
/// log an error and give an empty geometry. So do sections without points.
pub fn loft_geometry(sections: &[Vec<Vector3>], options: &LoftGeometryOptions) -> BufferGeometry {
    let rows = sections.len();
    if rows < 2 {
        eprintln!("THREE.LoftGeometry: At least two sections are required.");
        return BufferGeometry::new();
    }
    let columns = sections[0].len();
    if sections.iter().any(|section| section.len() != columns) {
        eprintln!("THREE.LoftGeometry: All sections must have the same number of points.");
        return BufferGeometry::new();
    }
    if columns == 0 {
        eprintln!("THREE.LoftGeometry: Sections must have points.");
        return BufferGeometry::new();
    }

    // closed sections repeat their first point so the surface can wrap
    // around with continuous uvs
    let points_per_row = if options.closed { columns + 1 } else { columns };

    let mut buffers = Buffers::default();
    generate_wall(sections, points_per_row, &mut buffers);
    if options.cap_start {
        generate_cap(&sections[0], &sections[1], &mut buffers);
    }
    if options.cap_end {
        generate_cap(&sections[rows - 1], &sections[rows - 2], &mut buffers);
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_index(&buffers.indices);
    geometry.set_attribute("position", BufferAttribute::new(buffers.vertices, 3));
    geometry.set_attribute("uv", BufferAttribute::new(buffers.uvs, 2));
    geometry.compute_vertex_normals();

    if options.closed {
        smooth_seam(&mut geometry, rows, points_per_row);
    }
    geometry
}

/// The surface between the sections.
fn generate_wall(sections: &[Vec<Vector3>], points_per_row: usize, buffers: &mut Buffers) {
    let rows = sections.len();
    let columns = sections[0].len();

    // uvs follow arc length so uneven sections and points map evenly
    let mut row_u = vec![0.0];
    for i in 1..rows {
        let mut distance = 0.0;
        for j in 0..columns {
            distance += sections[i][j].distance_to(&sections[i - 1][j]);
        }
        row_u.push(row_u[i - 1] + distance / columns as f64);
    }
    let total_u = row_u[rows - 1];

    for (i, section) in sections.iter().enumerate() {
        // distance around the section
        let mut col_v = vec![0.0];
        for j in 1..points_per_row {
            col_v.push(col_v[j - 1] + section[j % columns].distance_to(&section[j - 1]));
        }
        let total_v = col_v[points_per_row - 1];

        for (j, v) in col_v.iter().enumerate() {
            push_vector3(&mut buffers.vertices, &section[j % columns]);
            let u = if total_u > 0.0 {
                row_u[i] / total_u
            } else {
                i as f64 / (rows - 1) as f64
            };
            let v = if total_v > 0.0 {
                v / total_v
            } else {
                j as f64 / (points_per_row - 1) as f64
            };
            buffers.uvs.extend([u as f32, v as f32]);
        }
    }

    for i in 0..rows - 1 {
        for j in 0..points_per_row - 1 {
            let a = (i * points_per_row + j) as u32;
            let b = a + 1;
            let d = ((i + 1) * points_per_row + j) as u32;
            let c = d + 1;
            buffers.indices.extend([a, b, d, b, c, d]);
        }
    }
}

/// `generateCap()`: fills `section`, facing away from `neighbor`.
fn generate_cap(section: &[Vector3], neighbor: &[Vector3], buffers: &mut Buffers) {
    /// Above this the normal is too close to the x axis to derive a tangent
    /// from it.
    const NEAR_X_AXIS: f64 = 0.9;
    let columns = section.len();

    // the section's centroid, and its plane's normal via Newell's method
    let mut centroid = Vector3::new(0.0, 0.0, 0.0);
    let mut normal = Vector3::new(0.0, 0.0, 0.0);
    for (i, p) in section.iter().enumerate() {
        let q = &section[(i + 1) % columns];
        centroid.add(p);
        normal.x += (p.y - q.y) * (p.z + q.z);
        normal.y += (p.z - q.z) * (p.x + q.x);
        normal.z += (p.x - q.x) * (p.y + q.y);
    }
    centroid.divide_scalar(columns as f64);
    normal.normalize();

    // make sure the cap faces away from the rest of the surface
    let mut inward = Vector3::new(0.0, 0.0, 0.0);
    for point in neighbor {
        inward.add(point);
    }
    inward.divide_scalar(columns as f64).sub(&centroid);
    if normal.dot(&inward) > 0.0 {
        normal.negate();
    }

    // project the section onto the cap plane
    let axis = if normal.x.abs() > NEAR_X_AXIS {
        Vector3::new(0.0, 1.0, 0.0)
    } else {
        Vector3::new(1.0, 0.0, 0.0)
    };
    let bitangent = normal.crossed(&axis).normalized();
    let tangent = bitangent.crossed(&normal);

    let mut points = section.to_vec();
    let mut contour: Vec<Vector2> = points
        .iter()
        .map(|point| {
            let mut offset = *point;
            offset.sub(&centroid);
            Vector2::new(offset.dot(&tangent), offset.dot(&bitangent))
        })
        .collect();

    // triangulateShape() expects contours in counterclockwise order
    if is_clock_wise(&contour) {
        contour.reverse();
        points.reverse();
    }

    // uvs come from the contour's bounding box. Measured before
    // triangulate_shape(), which drops a repeated last point; three.js
    // measures after it and then throws on the missing point.
    let mut min = Vector2::new(f64::INFINITY, f64::INFINITY);
    let mut max = Vector2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for point in &contour {
        min.min(point);
        max.max(point);
    }
    let width = (max.x - min.x).max(f64::EPSILON);
    let height = (max.y - min.y).max(f64::EPSILON);

    // cap vertices are not shared with the wall so the cap is flat shaded
    // with a hard edge
    let index_offset = (buffers.vertices.len() / 3) as u32;
    for (point, projected) in points.iter().zip(&contour) {
        push_vector3(&mut buffers.vertices, point);
        buffers.uvs.extend([
            ((projected.x - min.x) / width) as f32,
            ((projected.y - min.y) / height) as f32,
        ]);
    }
    for face in triangulate_shape(&mut contour, &mut []) {
        buffers
            .indices
            .extend(face.map(|vertex| index_offset + vertex as u32));
    }
}

/// The seam vertices of closed sections are duplicated, so their computed
/// normals must be averaged to achieve smooth shading across the seam.
fn smooth_seam(geometry: &mut BufferGeometry, rows: usize, points_per_row: usize) {
    let Some(normals) = geometry.get_attribute_mut("normal") else {
        return;
    };
    for i in 0..rows {
        let a = i * points_per_row;
        let b = a + points_per_row - 1;
        let mut normal = normals.get_vector3(a);
        normal.add(&normals.get_vector3(b)).normalize();
        normals.set_xyz(a, normal.x, normal.y, normal.z);
        normals.set_xyz(b, normal.x, normal.y, normal.z);
    }
}
