// Translated to Rust, and altered, from src/simplifier.cpp of meshoptimizer 1.1
// (https://github.com/zeux/meshoptimizer), revision 9b0d44ac, whose licence is:
//
// MIT License
//
// Copyright (c) 2016-2026 Arseny Kapoulkine
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! The part of [meshoptimizer](https://github.com/zeux/meshoptimizer)'s
//! simplifier that `SimplifyModifier` uses: `meshopt_simplify()` and
//! `meshopt_simplifyWithAttributes()` without options or locked vertices.
//!
//! three.js runs the same code as WebAssembly. All arithmetic is in `f32` and
//! in the original order, so the results are equal.

mod collapse;
mod quadric;
mod topology;

use quadric::Quadrics;
use topology::{Adjacency, Topology};

pub(super) type Vec3 = [f32; 3];

/// What to simplify. The indices are within `positions`, in whole triangles.
pub(super) struct Input<'a> {
    pub indices: &'a [usize],
    pub positions: &'a [Vec3],
    /// `weights.len()` numbers per vertex.
    pub attributes: &'a [f32],
    /// All above zero.
    pub weights: &'a [f32],
    pub target_index_count: usize,
    /// Relative to the size of the mesh.
    pub target_error: f32,
}

/// The indices that are left after collapsing the edges that matter least.
pub(super) fn simplify(input: &Input) -> Vec<usize> {
    let vertex_count = input.positions.len();
    let mut indices = input.indices.to_vec();
    let mut topology = Topology::new(&indices, input.positions);
    let positions = rescale_positions(input.positions);
    let mut quadrics = Quadrics::new(&indices, &positions, input, &topology);

    let error_limit = input.target_error * input.target_error;
    let mut result_error = 0.0;
    while indices.len() > input.target_index_count {
        let adjacency = Adjacency::new(&indices, vertex_count, Some(&topology.remap));
        let mut collapses = collapse::pick(&indices, &topology);
        if collapses.is_empty() {
            break;
        }
        for collapse in &mut collapses {
            quadrics.rank(collapse, &positions, &topology);
        }
        let order = collapse::sort(&collapses);
        let triangle_goal = (indices.len() - input.target_index_count) / 3;
        let pass = collapse::Pass {
            collapses: &collapses,
            order: &order,
            topology: &topology,
            positions: &positions,
            adjacency: &adjacency,
            triangle_goal,
            error_limit,
        };
        let Some(remap) = pass.perform(&mut result_error) else {
            break;
        };

        quadrics.update(&remap, &topology.remap);
        topology.remap_loops(&remap);
        indices = remap_indices(&indices, &remap, &topology.remap);
    }
    indices
}

/// `rescalePositions()`: into the unit cube, by one factor for all axes.
fn rescale_positions(positions: &[Vec3]) -> Vec<Vec3> {
    let (mut min, mut max) = ([f32::MAX; 3], [-f32::MAX; 3]);
    for position in positions {
        for axis in 0..3 {
            let v = position[axis];
            if min[axis] > v {
                min[axis] = v;
            }
            if max[axis] < v {
                max[axis] = v;
            }
        }
    }
    let mut extent = 0.0;
    for axis in 0..3 {
        let size = max[axis] - min[axis];
        extent = if size < extent { extent } else { size };
    }
    let scale = if extent == 0.0 { 0.0 } else { 1.0 / extent };
    positions
        .iter()
        .map(|p| [0, 1, 2].map(|axis| (p[axis] - min[axis]) * scale))
        .collect()
}

/// `remapIndexBuffer()`: also drops the triangles that lost their area.
fn remap_indices(indices: &[usize], collapsed: &[usize], remap: &[usize]) -> Vec<usize> {
    let mut result = Vec::with_capacity(indices.len());
    for triangle in indices.as_chunks::<3>().0 {
        let v = triangle.map(|i| collapsed[i]);
        let r = v.map(|i| remap[i]);
        if r[0] != r[1] && r[0] != r[2] && r[1] != r[2] {
            result.extend(v);
        }
    }
    result
}
