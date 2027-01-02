//
// Copyright (C) 2011 by Morten S. Mikkelsen
//
// This software is provided 'as-is', without any express or implied
// warranty. In no event will the authors be held liable for any damages
// arising from the use of this software.
//
// Permission is granted to anyone to use this software for any purpose,
// including commercial applications, and to alter it and redistribute it
// freely, subject to the following restrictions:
//
// 1. The origin of this software must not be misrepresented; you must not
//    claim that you wrote the original software. If you use this software
//    in a product, an acknowledgment in the product documentation would be
//    appreciated but is not required.
// 2. Altered source versions must be plainly marked as such, and must not be
//    misrepresented as being the original software.
// 3. This notice may not be removed or altered from any source distribution.

//! Port of `three.js/examples/jsm/libs/mikktspace.module.js`, which is itself
//! altered from the [MikkTSpace reference implementation](https://github.com/mmikk/MikkTSpace/tree/3e895b49d05ea07e4c2133156cfa94369e19e409).
//!
//! It covers unindexed triangles, the default 180 degree threshold and the
//! basic output of a tangent and a sign. Like the JavaScript version, it looks
//! at every edge bucket, where the reference skips the last ones, so some
//! meshes get other tangents than from the reference.

use std::collections::HashMap;

use crate::Error;

/// Exact `f32` rounding matters: it decides which corners form a subgroup.
type Vec3 = [f32; 3];

/// A triangle whose texture coordinates have no area: it joins any group.
const GROUP_WITH_ANY: u8 = 4;
/// A triangle whose texture is not mirrored.
const ORIENTATION_PRESERVING: u8 = 8;

/// The derivatives of the position along `u` and `v`.
type Derivatives = [Vec3; 2];

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scaled(v: Vec3, s: f32) -> Vec3 {
    v.map(|c| c * s)
}

fn is_non_zero(v: Vec3) -> bool {
    v.iter().any(|c| c.abs() > f32::MIN_POSITIVE)
}

fn normalized(v: Vec3) -> Vec3 {
    if is_non_zero(v) {
        scaled(v, 1.0 / length(v))
    } else {
        v
    }
}

fn project_and_normalize(v: Vec3, normal: Vec3) -> Vec3 {
    normalized(sub(v, scaled(normal, dot(v, normal))))
}

/// One vertex as `position`, `normal`, `uv`.
type VertexKey = [u32; 8];

struct Mesh<'a> {
    position: &'a [f32],
    normal: &'a [f32],
    texcoord: &'a [f32],
}

impl Mesh<'_> {
    fn position(&self, vertex: usize) -> Vec3 {
        let i = vertex * 3;
        [self.position[i], self.position[i + 1], self.position[i + 2]]
    }

    fn normal(&self, vertex: usize) -> Vec3 {
        let i = vertex * 3;
        [self.normal[i], self.normal[i + 1], self.normal[i + 2]]
    }

    fn texcoord(&self, vertex: usize) -> [f32; 2] {
        [self.texcoord[vertex * 2], self.texcoord[vertex * 2 + 1]]
    }

    /// The first vertex equal to each one. A vertex with a NaN equals none.
    fn weld(&self, vertex_count: usize) -> Vec<usize> {
        let mut first: HashMap<VertexKey, usize> = HashMap::with_capacity(vertex_count);
        (0..vertex_count)
            .map(|v| {
                let ([a, b, c], [d, e, f], [g, h]) =
                    (self.position(v), self.normal(v), self.texcoord(v));
                let components = [a, b, c, d, e, f, g, h];
                if components.iter().any(|c| c.is_nan()) {
                    return v;
                }
                // adding zero turns -0 into 0, which it equals
                *first
                    .entry(components.map(|c| (c + 0.0).to_bits()))
                    .or_insert(v)
            })
            .collect()
    }
}

/// The triangles that have three distinct positions.
struct Triangles {
    /// The welded vertex of each corner.
    vertices: Vec<usize>,
    /// The number of each triangle in the input.
    originals: Vec<usize>,
    flags: Vec<u8>,
    derivatives: Vec<Derivatives>,
    /// The triangle across the edge that starts at each corner.
    neighbors: Vec<Option<usize>>,
}

impl Triangles {
    /// The corner of the input, and so the output vertex, of `corner`.
    fn original_corner(&self, corner: usize) -> usize {
        self.originals[corner / 3] * 3 + corner % 3
    }
}

/// `generateTangents( position, normal, texcoord )` — four numbers per vertex:
/// the tangent and its handedness. The normals should be normalized.
///
/// # Errors
///
/// [`Error::InvalidGeometry`] when the lengths do not match or do not hold
/// whole triangles.
pub fn generate_tangents(
    position: &[f32],
    normal: &[f32],
    texcoord: &[f32],
) -> Result<Vec<f32>, Error> {
    let vertex_count = position.len() / 3;
    if !position.len().is_multiple_of(9)
        || normal.len() != position.len()
        || texcoord.len() != vertex_count * 2
    {
        return Err(Error::InvalidGeometry {
            operation: "MikkTSpace",
            reason: "Expected matching unindexed triangle attributes.".into(),
        });
    }

    let mut output = [1.0, 0.0, 0.0, -1.0].repeat(vertex_count);
    let mesh = Mesh {
        position,
        normal,
        texcoord,
    };
    let welded = mesh.weld(vertex_count);
    let triangles = build_triangles(&mesh, &welded);
    generate_tangent_spaces(&mesh, triangles, &welded, &mut output);
    Ok(output)
}

fn build_triangles(mesh: &Mesh, welded: &[usize]) -> Triangles {
    let mut vertices = Vec::with_capacity(welded.len());
    let mut originals = Vec::with_capacity(welded.len() / 3);
    for (f, corners) in welded.as_chunks::<3>().0.iter().enumerate() {
        let [a, b, c] = [f * 3, f * 3 + 1, f * 3 + 2].map(|v| mesh.position(v));
        if a != b && a != c && b != c {
            originals.push(f);
            vertices.extend_from_slice(corners);
        }
    }
    let (flags, derivatives) = vertices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| face_derivatives(mesh, *t))
        .unzip();
    let neighbors = build_neighbors(&vertices);
    Triangles {
        vertices,
        originals,
        flags,
        derivatives,
        neighbors,
    }
}

fn face_derivatives(mesh: &Mesh, [a, b, c]: [usize; 3]) -> (u8, Derivatives) {
    let [ta, tb, tc] = [a, b, c].map(|v| mesh.texcoord(v));
    let (x1, y1) = (tb[0] - ta[0], tb[1] - ta[1]);
    let (x2, y2) = (tc[0] - ta[0], tc[1] - ta[1]);
    let d1 = sub(mesh.position(b), mesh.position(a));
    let d2 = sub(mesh.position(c), mesh.position(a));

    let area = x1 * y2 - y1 * x2;
    let orientation = if area > 0.0 {
        ORIENTATION_PRESERVING
    } else {
        0
    };
    let mut derivatives = [[0.0; 3]; 2];
    // also true for a NaN
    let has_area = area.abs() > f32::MIN_POSITIVE;
    if !has_area {
        return (GROUP_WITH_ANY | orientation, derivatives);
    }

    let along_u = sub(scaled(d1, y2), scaled(d2, y1));
    let along_v = [0, 1, 2].map(|i| -x2 * d1[i] + x1 * d2[i]);
    let sign = if area > 0.0 { 1.0 } else { -1.0 };
    let mut regular = true;
    for (derivative, along) in derivatives.iter_mut().zip([along_u, along_v]) {
        let length = length(along);
        if length.abs() > f32::MIN_POSITIVE {
            *derivative = scaled(along, sign / length);
        }
        regular &= (length / area.abs()).abs() > f32::MIN_POSITIVE;
    }
    let group = if regular { 0 } else { GROUP_WITH_ANY };
    (group | orientation, derivatives)
}

/// The corner after `corner` in its triangle.
fn next_corner(corner: usize) -> usize {
    corner - corner % 3 + (corner + 1) % 3
}

/// The corner before `corner` in its triangle.
fn previous_corner(corner: usize) -> usize {
    corner - corner % 3 + (corner + 2) % 3
}

fn build_neighbors(vertices: &[usize]) -> Vec<Option<usize>> {
    // the edges between the same two vertices, in ascending order
    let mut edges: HashMap<(usize, usize), Vec<usize>> = HashMap::with_capacity(vertices.len());
    let key = |edge: usize| {
        let (a, b) = (vertices[edge], vertices[next_corner(edge)]);
        (a.min(b), a.max(b))
    };
    for edge in 0..vertices.len() {
        edges.entry(key(edge)).or_default().push(edge);
    }

    let mut neighbors = vec![None; vertices.len()];
    for edge in 0..vertices.len() {
        if neighbors[edge].is_some() {
            continue;
        }
        let opposite = edges[&key(edge)].iter().copied().find(|&other| {
            other > edge
                && neighbors[other].is_none()
                && vertices[edge] == vertices[next_corner(other)]
                && vertices[next_corner(edge)] == vertices[other]
        });
        if let Some(other) = opposite {
            neighbors[edge] = Some(other / 3);
            neighbors[other] = Some(edge / 3);
        }
    }
    neighbors
}

fn generate_tangent_spaces(
    mesh: &Mesh,
    mut triangles: Triangles,
    welded: &[usize],
    output: &mut [f32],
) {
    let corner_count = triangles.vertices.len();
    let mut assigned = vec![false; corner_count];
    for seed in 0..corner_count {
        if assigned[seed] || triangles.flags[seed / 3] & GROUP_WITH_ANY != 0 {
            continue;
        }
        let orientation = triangles.flags[seed / 3] & ORIENTATION_PRESERVING;
        let group = connected_corners(&mut triangles, &mut assigned, seed);
        let sign = if orientation != 0 { 1.0 } else { -1.0 };
        for (&corner, [x, y, z]) in group.iter().zip(group_tangents(mesh, &triangles, &group)) {
            let at = triangles.original_corner(corner) * 4;
            output[at..at + 4].copy_from_slice(&[x, y, z, sign]);
        }
    }

    // a triangle left out takes the tangents of the first equal vertices
    let mut first_tangent = vec![None; welded.len()];
    for (corner, &vertex) in triangles.vertices.iter().enumerate() {
        first_tangent[vertex].get_or_insert(triangles.original_corner(corner) * 4);
    }
    let mut kept = vec![false; welded.len() / 3];
    for &f in &triangles.originals {
        kept[f] = true;
    }
    for v in (0..welded.len()).filter(|v| !kept[v / 3]) {
        if let Some(from) = first_tangent[welded[v]] {
            output.copy_within(from..from + 4, v * 4);
        }
    }
}

/// The corners at the vertex of `seed` that its triangle reaches across edges
/// without a change of orientation, in ascending order.
fn connected_corners(triangles: &mut Triangles, assigned: &mut [bool], seed: usize) -> Vec<usize> {
    let vertex = triangles.vertices[seed];
    let orientation = triangles.flags[seed / 3] & ORIENTATION_PRESERVING;
    let mut group = Vec::new();
    let mut stack = vec![seed / 3];
    while let Some(f) = stack.pop() {
        let base = f * 3;
        let of_triangle = &triangles.vertices[base..base + 3];
        let c = of_triangle.iter().position(|&v| v == vertex).unwrap_or(2);
        let corner = base + c;
        if assigned[corner] {
            continue;
        }

        // the first group to reach a triangle without area sets its orientation
        let flags = &mut triangles.flags[f];
        if *flags & GROUP_WITH_ANY != 0 && !assigned[base..base + 3].contains(&true) {
            *flags = *flags & !ORIENTATION_PRESERVING | orientation;
        }
        if *flags & ORIENTATION_PRESERVING != orientation {
            continue;
        }

        assigned[corner] = true;
        group.push(corner);
        // the left neighbour goes last, so that it comes first
        stack.extend(triangles.neighbors[previous_corner(corner)]);
        stack.extend(triangles.neighbors[corner]);
    }
    group.sort_unstable();
    group
}

/// The tangent of each corner in a group: the average, weighted by angle, of
/// those whose derivatives do not point the opposite way.
fn group_tangents(mesh: &Mesh, triangles: &Triangles, group: &[usize]) -> Vec<Vec3> {
    let vertex = triangles.vertices[group[0]];
    let (origin, normal) = (mesh.position(vertex), mesh.normal(vertex));
    let without_area = |corner: usize| triangles.flags[corner / 3] & GROUP_WITH_ANY != 0;

    let projected: Vec<Derivatives> = group
        .iter()
        .map(|&corner| triangles.derivatives[corner / 3].map(|d| project_and_normalize(d, normal)))
        .collect();
    let angles: Vec<f32> = group
        .iter()
        .map(|&corner| {
            if without_area(corner) {
                return 0.0;
            }
            let [before, after] = [previous_corner(corner), next_corner(corner)].map(|c| {
                let edge = sub(mesh.position(triangles.vertices[c]), origin);
                project_and_normalize(edge, normal)
            });
            f64::from(dot(before, after)).clamp(-1.0, 1.0).acos() as f32
        })
        .collect();

    let mut previous: Option<(Vec<usize>, Vec3)> = None;
    let mut tangents = Vec::with_capacity(group.len());
    for (i, &corner) in group.iter().enumerate() {
        let subgroup: Vec<usize> = (0..group.len())
            .filter(|&j| {
                i == j
                    || without_area(corner)
                    || without_area(group[j])
                    || (0..2).all(|d| dot(projected[i][d], projected[j][d]) > -1.0)
            })
            .collect();
        // most groups do not split, so this runs once for them
        let tangent = match previous.take() {
            Some((members, tangent)) if members == subgroup => tangent,
            _ => {
                let mut sum = [0.0; 3];
                for &j in subgroup.iter().filter(|&&j| !without_area(group[j])) {
                    let weighted = scaled(projected[j][0], angles[j]);
                    sum = [0, 1, 2].map(|c| sum[c] + weighted[c]);
                }
                normalized(sum)
            }
        };
        tangents.push(tangent);
        previous = Some((subgroup, tangent));
    }
    tangents
}
