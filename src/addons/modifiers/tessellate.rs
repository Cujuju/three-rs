//! Port of `three.js/examples/jsm/modifiers/TessellateModifier.js`.

use crate::addons::buffer_geometry_convert::raw_component;
use crate::addons::geometry_access::{expand_index, require_attribute};
use crate::core::{BufferAttribute, BufferGeometry};
use crate::Error;

/// `TessellateModifier` — splits every edge longer than a maximum length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TessellateModifier {
    /// `TessellateModifier.maxEdgeLength`.
    pub max_edge_length: f64,
    /// `TessellateModifier.maxIterations` — how often every triangle may be
    /// halved.
    pub max_iterations: usize,
}

impl Default for TessellateModifier {
    fn default() -> Self {
        Self {
            max_edge_length: 0.1,
            max_iterations: 6,
        }
    }
}

/// The attributes that `modify()` carries over, with their item sizes.
/// `position` comes first: its lengths decide the splits.
const STREAMS: [(&str, usize); 5] = [
    ("position", 3),
    ("normal", 3),
    ("color", 3),
    ("uv", 2),
    ("uv1", 2),
];

/// One attribute's items, a flat list of `size` numbers each.
struct Stream {
    name: &'static str,
    size: usize,
    data: Vec<f64>,
}

/// The two triangles that replace one, as corners `a`, `b`, `c` (0 to 2) and
/// the midpoint (3).
type Halves = [[usize; 3]; 2];

/// The corner that stands for the midpoint in [`Halves`].
const MIDPOINT: usize = 3;

impl TessellateModifier {
    /// `new TessellateModifier( maxEdgeLength, maxIterations )`.
    pub fn new(max_edge_length: f64, max_iterations: usize) -> Self {
        Self {
            max_edge_length,
            max_iterations,
        }
    }

    /// `TessellateModifier.modify( geometry )` — a new, non-indexed geometry.
    /// It has the `position`, `normal`, `color` (red, green and blue), `uv` and
    /// `uv1` attributes of `geometry` as `Float32`, and nothing else.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidGeometry`] when there is no `position` attribute that
    /// the CPU can read. three.js throws.
    pub fn modify(&self, geometry: &BufferGeometry) -> Result<BufferGeometry, Error> {
        const OPERATION: &str = "TessellateModifier";
        require_attribute(geometry, "position", OPERATION)?;

        let unindexed = expand_index(geometry, OPERATION)?;
        let geometry = unindexed.as_ref().unwrap_or(geometry);
        let triangles = require_attribute(geometry, "position", OPERATION)?.count() / 3;

        let mut streams = Vec::new();
        for (name, size) in STREAMS {
            if geometry.has_attribute(name) {
                let attribute = require_attribute(geometry, name, OPERATION)?;
                streams.push(Stream::read(name, size, attribute, triangles * 3));
            }
        }

        for _ in 0..self.max_iterations {
            if !self.halve(&mut streams) {
                break;
            }
        }

        let mut result = BufferGeometry::new();
        for stream in streams {
            let data = stream.data.iter().map(|&v| v as f32).collect();
            result.set_attribute(stream.name, BufferAttribute::new(data, stream.size));
        }
        Ok(result)
    }

    /// Halves every triangle that has too long an edge. False when none had.
    fn halve(&self, streams: &mut [Stream]) -> bool {
        let splits: Vec<Option<(usize, usize, Halves)>> = streams[0]
            .data
            .as_chunks::<9>()
            .0
            .iter()
            .map(|triangle| self.split(triangle))
            .collect();

        for stream in streams {
            let size = stream.size;
            let old = std::mem::take(&mut stream.data);
            for (triangle, split) in old.chunks_exact(3 * size).zip(&splits) {
                let Some((from, to, halves)) = split else {
                    stream.data.extend_from_slice(triangle);
                    continue;
                };
                let corner = |i: usize| &triangle[i * size..(i + 1) * size];
                let middle: Vec<f64> = corner(*from)
                    .iter()
                    .zip(corner(*to))
                    .map(|(a, b)| a + (b - a) * 0.5)
                    .collect();
                for &i in halves.iter().flatten() {
                    let item = if i == MIDPOINT { &middle } else { corner(i) };
                    stream.data.extend_from_slice(item);
                }
            }
        }

        splits.iter().any(Option::is_some)
    }

    /// The edge to split and the resulting triangles, if an edge is too long.
    fn split(&self, triangle: &[f64]) -> Option<(usize, usize, Halves)> {
        let length_squared = |i: usize, j: usize| -> f64 {
            let [dx, dy, dz] = [0, 1, 2].map(|c| triangle[i * 3 + c] - triangle[j * 3 + c]);
            dx * dx + dy * dy + dz * dz
        };
        let (ab, bc, ac) = (
            length_squared(0, 1),
            length_squared(1, 2),
            length_squared(0, 2),
        );
        let max = self.max_edge_length * self.max_edge_length;
        if !(ab > max || bc > max || ac > max) {
            return None;
        }

        Some(if ab >= bc && ab >= ac {
            (0, 1, [[0, MIDPOINT, 2], [MIDPOINT, 1, 2]])
        } else if bc >= ab && bc >= ac {
            (1, 2, [[0, 1, MIDPOINT], [MIDPOINT, 2, 0]])
        } else {
            (0, 2, [[0, 1, MIDPOINT], [MIDPOINT, 1, 2]])
        })
    }
}

impl Stream {
    fn read(name: &'static str, size: usize, attribute: &BufferAttribute, count: usize) -> Self {
        let data = (0..count)
            .flat_map(|i| (0..size).map(move |c| (i, c)))
            .map(|(i, c)| raw_component(attribute, i, c))
            .collect();
        Self { name, size, data }
    }
}
