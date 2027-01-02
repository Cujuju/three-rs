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

//! Which vertices share a position, and what kind of edges meet at them.

use std::collections::HashMap;

use super::Vec3;

/// `EdgeAdjacency`: for each vertex, the next and previous corner of every
/// triangle around it.
pub(super) struct Adjacency {
    offsets: Vec<usize>,
    edges: Vec<(usize, usize)>,
}

impl Adjacency {
    /// `updateEdgeAdjacency()`. With `remap`, by position.
    pub fn new(indices: &[usize], vertex_count: usize, remap: Option<&[usize]>) -> Self {
        let vertex = |i: usize| remap.map_or(i, |remap| remap[i]);
        let mut offsets = vec![0; vertex_count + 1];
        for &i in indices {
            offsets[vertex(i) + 1] += 1;
        }
        for i in 0..vertex_count {
            offsets[i + 1] += offsets[i];
        }

        let mut cursors = offsets.clone();
        let mut edges = vec![(0, 0); indices.len()];
        for triangle in indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(vertex);
            for (v, next, previous) in [(a, b, c), (b, c, a), (c, a, b)] {
                edges[cursors[v]] = (next, previous);
                cursors[v] += 1;
            }
        }
        Self { offsets, edges }
    }

    pub fn around(&self, vertex: usize) -> &[(usize, usize)] {
        &self.edges[self.offsets[vertex]..self.offsets[vertex + 1]]
    }

    fn has_edge(&self, a: usize, b: usize) -> bool {
        self.around(a).iter().any(|&(next, _)| next == b)
    }
}

/// `VertexKind`. `Kind_Complex` needs an option that three.js does not set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Neither on an attribute seam nor on a border.
    Manifold,
    /// Not on a seam, with exactly two open edges.
    Border,
    /// On a seam, with exactly two seam edges.
    Seam,
    /// Anything else. It cannot move.
    Locked,
}

impl Kind {
    /// `kCanCollapse`: whether a vertex may move onto one of kind `target`.
    pub fn can_collapse(self, target: Kind) -> bool {
        match self {
            Kind::Manifold => true,
            Kind::Border | Kind::Seam => target == self || target == Kind::Locked,
            Kind::Locked => false,
        }
    }

    /// `kHasOpposite`: whether an edge between the kinds occurs both ways.
    pub fn has_opposite(self, other: Kind) -> bool {
        match (self, other) {
            (Kind::Manifold, _) | (_, Kind::Manifold) => true,
            (Kind::Seam, _) | (_, Kind::Seam) => true,
            (Kind::Border | Kind::Locked, Kind::Border | Kind::Locked) => false,
        }
    }

    /// Whether the vertex lies on an edge loop.
    pub fn has_loop(self) -> bool {
        matches!(self, Kind::Border | Kind::Seam)
    }
}

pub(super) struct Topology {
    /// The first vertex with the same position.
    pub remap: Vec<usize>,
    /// The next vertex with the same position, in a cycle.
    pub wedge: Vec<usize>,
    pub kind: Vec<Kind>,
    /// The end of the open edge that starts at a vertex, or the vertex itself
    /// if there are several.
    pub outgoing: Vec<Option<usize>>,
    /// The start of the open edge that ends at a vertex, likewise.
    pub incoming: Vec<Option<usize>>,
}

impl Topology {
    pub fn new(indices: &[usize], positions: &[Vec3]) -> Self {
        let remap = position_remap(positions);
        let mut wedge: Vec<usize> = (0..remap.len()).collect();
        for (i, &r) in remap.iter().enumerate() {
            if r != i {
                wedge[i] = wedge[r];
                wedge[r] = i;
            }
        }

        let adjacency = Adjacency::new(indices, positions.len(), None);
        let (outgoing, incoming) = open_edges(&adjacency, positions.len());
        let mut topology = Self {
            remap,
            wedge,
            kind: Vec::with_capacity(positions.len()),
            outgoing,
            incoming,
        };
        for i in 0..positions.len() {
            let first = topology.remap[i];
            let kind = if first == i {
                topology.classify(i)
            } else {
                topology.kind[first]
            };
            topology.kind.push(kind);
        }
        topology
    }

    /// `classifyVertices()` for the first vertex of a position.
    fn classify(&self, i: usize) -> Kind {
        let remap = |v: usize| self.remap[v];
        let w = self.wedge[i];
        let open = |v: usize| (self.incoming[v], self.outgoing[v]);

        if w == i {
            return match open(i) {
                (None, None) => Kind::Manifold,
                // half a seam: a vertex at the end of one
                (Some(from), Some(to)) if remap(from) == remap(to) && from != i => Kind::Seam,
                (from, to) if from != Some(i) && to != Some(i) => Kind::Border,
                _ => Kind::Locked,
            };
        }
        if self.wedge[w] != i {
            return Kind::Locked;
        }
        // the open edges of both vertices have to connect the same positions
        match (open(i), open(w)) {
            ((Some(from_i), Some(to_i)), (Some(from_w), Some(to_w)))
                if from_i != i
                    && to_i != i
                    && from_w != w
                    && to_w != w
                    && remap(from_i) == remap(to_w)
                    && remap(to_i) == remap(from_w)
                    && remap(from_i) != remap(to_i) =>
            {
                Kind::Seam
            }
            _ => Kind::Locked,
        }
    }

    /// For the collapse `from` -> `to` of a seam, that of the other side.
    pub fn seam_pair(&self, from: usize, to: usize) -> (usize, usize) {
        let pair = self.wedge[from];
        let target = if self.outgoing[from] == Some(to) {
            self.incoming[pair]
        } else {
            self.outgoing[pair]
        };
        (pair, target.unwrap_or(self.wedge[to]))
    }

    /// `remapEdgeLoops()` in both directions.
    pub fn remap_loops(&mut self, collapsed: &[usize]) {
        for edges in [&mut self.outgoing, &mut self.incoming] {
            for i in 0..edges.len() {
                let Some(end) = edges[i] else { continue };
                let target = collapsed[end];
                // the edge collapsed against the direction of the loop
                edges[i] = if i == target {
                    edges[end].map(|next| collapsed[next])
                } else {
                    Some(target)
                };
            }
        }
    }
}

/// `buildPositionRemap()`. A position with a NaN equals no other.
fn position_remap(positions: &[Vec3]) -> Vec<usize> {
    let mut first: HashMap<[u32; 3], usize> = HashMap::with_capacity(positions.len());
    positions
        .iter()
        .enumerate()
        .map(|(i, position)| {
            if position.iter().any(|c| c.is_nan()) {
                return i;
            }
            // adding zero turns -0 into 0, which it equals
            *first
                .entry(position.map(|c| (c + 0.0).to_bits()))
                .or_insert(i)
        })
        .collect()
}

type OpenEdges = Vec<Option<usize>>;

/// The outgoing and incoming open edges of each vertex.
fn open_edges(adjacency: &Adjacency, vertex_count: usize) -> (OpenEdges, OpenEdges) {
    let mut outgoing = vec![None; vertex_count];
    let mut incoming = vec![None; vertex_count];
    for vertex in 0..vertex_count {
        for &(target, _) in adjacency.around(vertex) {
            if target == vertex {
                // a degenerate triangle: count it as several open edges
                incoming[vertex] = Some(vertex);
                outgoing[vertex] = Some(vertex);
            } else if !adjacency.has_edge(target, vertex) {
                incoming[target] = Some(if incoming[target].is_none() {
                    vertex
                } else {
                    target
                });
                outgoing[vertex] = Some(if outgoing[vertex].is_none() {
                    target
                } else {
                    vertex
                });
            }
        }
    }
    (outgoing, incoming)
}
