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

//! Picking, ordering and performing the edge collapses of one pass.

use super::topology::{Adjacency, Kind, Topology};
use super::Vec3;

/// The move of vertex `from` onto `to`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Collapse {
    pub from: usize,
    pub to: usize,
    /// Whether the reverse is possible too.
    pub bidirectional: bool,
    pub error: f32,
}

/// `pickEdgeCollapses()`: each edge that can collapse, once.
pub(super) fn pick(indices: &[usize], topology: &Topology) -> Vec<Collapse> {
    let mut collapses = Vec::new();
    for triangle in indices.as_chunks::<3>().0 {
        for e in 0..3 {
            let (i0, i1) = (triangle[e], triangle[(e + 1) % 3]);
            let (r0, r1) = (topology.remap[i0], topology.remap[i1]);
            if r0 == r1 {
                continue;
            }
            let (k0, k1) = (topology.kind[i0], topology.kind[i1]);
            let (forward, backward) = (k0.can_collapse(k1), k1.can_collapse(k0));
            if !forward && !backward {
                continue;
            }
            // the opposite edge stands for both
            if k0.has_opposite(k1) && r1 > r0 {
                continue;
            }
            // an edge between two loops, or across one
            if k0.has_loop() && k1 != Kind::Manifold && topology.outgoing[i0] != Some(i1) {
                continue;
            }
            if k1.has_loop() && k0 != Kind::Manifold && topology.incoming[i1] != Some(i0) {
                continue;
            }
            let (from, to) = if forward { (i0, i1) } else { (i1, i0) };
            collapses.push(Collapse {
                from,
                to,
                bidirectional: forward && backward,
                error: 0.0,
            });
        }
    }
    collapses
}

/// The top bits of the exponent and mantissa that order the errors.
const SORT_BITS: u32 = 12;
/// Errors with an exponent of 32 or more share the last bin.
const SORT_BINS: usize = 2048 + 512;

/// `sortEdgeCollapses()`: by a coarse error, else in the order of picking.
pub(super) fn sort(collapses: &[Collapse]) -> Vec<usize> {
    let bin = |i: &usize| {
        let key = (collapses[*i].error.to_bits() << 1) >> (32 - SORT_BITS);
        (key as usize).min(SORT_BINS - 1)
    };
    let mut order: Vec<usize> = (0..collapses.len()).collect();
    order.sort_by_key(bin);
    order
}

/// How far above the error of the last collapse needed a pass may go.
const PASS_ERROR_BOUND: f32 = 1.5;
/// A pass goes on past its error goal until it did this part of its triangles.
const PASS_MINIMUM_PART: usize = 6;

pub(super) struct Pass<'a> {
    pub collapses: &'a [Collapse],
    pub order: &'a [usize],
    pub topology: &'a Topology,
    pub positions: &'a [Vec3],
    pub adjacency: &'a Adjacency,
    pub triangle_goal: usize,
    pub error_limit: f32,
}

impl Pass<'_> {
    /// `performEdgeCollapses()`: where each vertex goes. `None` if none moved.
    pub fn perform(&self, result_error: &mut f32) -> Option<Vec<usize>> {
        let topology = self.topology;
        let mut remap: Vec<usize> = (0..self.positions.len()).collect();
        let mut locked = vec![false; self.positions.len()];
        // most collapses remove two triangles
        let mut edge_goal = self.triangle_goal / 2;
        let mut triangles = 0;
        let mut moved = false;

        for &at in self.order {
            let collapse = &self.collapses[at];
            if collapse.error > self.error_limit || triangles >= self.triangle_goal {
                break;
            }
            let error_goal = self.order.get(edge_goal).map_or(f32::MAX, |&last| {
                PASS_ERROR_BOUND * self.collapses[last].error
            });
            if collapse.error > error_goal
                && collapse.error > *result_error
                && triangles > self.triangle_goal / PASS_MINIMUM_PART
            {
                break;
            }

            let (i0, i1) = (collapse.from, collapse.to);
            let (r0, r1) = (topology.remap[i0], topology.remap[i1]);
            // each vertex takes part in one collapse per pass
            if locked[r0] || locked[r1] {
                continue;
            }
            if self.flips_triangle(&remap, r0, r1) {
                edge_goal += 1;
                continue;
            }

            let kind = topology.kind[i0];
            remap[i0] = i1;
            if kind == Kind::Seam {
                let (s0, s1) = topology.seam_pair(i0, i1);
                remap[s0] = s1;
            }
            locked[r0] = true;
            locked[r1] = true;
            moved = true;
            triangles += if kind == Kind::Border { 1 } else { 2 };
            if *result_error < collapse.error {
                *result_error = collapse.error;
            }
        }
        moved.then_some(remap)
    }

    /// `hasTriangleFlips()`: whether the move turns a triangle around.
    fn flips_triangle(&self, remap: &[usize], from: usize, to: usize) -> bool {
        self.adjacency.around(from).iter().any(|&(next, previous)| {
            let (a, b) = (remap[next], remap[previous]);
            // else the triangle is gone, or goes with this collapse
            a != to
                && b != to
                && a != b
                && flips(
                    self.positions[a],
                    self.positions[b],
                    self.positions[from],
                    self.positions[to],
                )
        })
    }
}

/// The cosine of the largest turn of a triangle, about 75 degrees.
const FLIP_COSINE: f32 = 0.25;

/// `hasTriangleFlip()`: whether `a`, `b`, `c` turns when `d` replaces `c`.
fn flips(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> bool {
    let sub = |p: Vec3| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let (eb, ec, ed) = (sub(b), sub(c), sub(d));
    let (nbc, nbd) = (cross(eb, ec), cross(eb, ed));
    dot(nbc, nbd) <= FLIP_COSINE * (dot(nbc, nbc) * dot(nbd, nbd)).sqrt()
}

pub(super) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(super) fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
