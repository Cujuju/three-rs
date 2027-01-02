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

//! The error that a collapse causes, as quadric functions of the position.

use super::collapse::{cross, dot, Collapse};
use super::topology::{Kind, Topology};
use super::{Input, Vec3};

/// `Quadric`: `a00*x² + a11*y² + a22*z² + 2*(a10*xy + a20*xz + a21*yz) +
/// 2*(b0*x + b1*y + b2*z) + c`, and the weight `w`.
#[derive(Clone, Copy, Debug, Default)]
struct Quadric {
    a00: f32,
    a11: f32,
    a22: f32,
    a10: f32,
    a20: f32,
    a21: f32,
    b: Vec3,
    c: f32,
    w: f32,
}

/// `QuadricGrad`: `gx*x + gy*y + gz*z + gw`.
type Gradient = [f32; 4];

impl Quadric {
    fn add(&mut self, r: &Quadric) {
        self.a00 += r.a00;
        self.a11 += r.a11;
        self.a22 += r.a22;
        self.a10 += r.a10;
        self.a20 += r.a20;
        self.a21 += r.a21;
        for (b, rb) in self.b.iter_mut().zip(r.b) {
            *b += rb;
        }
        self.c += r.c;
        self.w += r.w;
    }

    fn eval(&self, [x, y, z]: Vec3) -> f32 {
        let rx = (self.b[0] + self.a10 * y) * 2.0 + self.a00 * x;
        let ry = (self.b[1] + self.a21 * z) * 2.0 + self.a11 * y;
        let rz = (self.b[2] + self.a20 * x) * 2.0 + self.a22 * z;
        self.c + rx * x + ry * y + rz * z
    }

    /// The error of the position `v`.
    fn error(&self, v: Vec3) -> f32 {
        let scale = if self.w == 0.0 { 0.0 } else { 1.0 / self.w };
        self.eval(v).abs() * scale
    }

    /// The error of the attributes `values` at the position `v`.
    fn attribute_error(&self, gradients: &[Gradient], v: Vec3, values: &[f32]) -> f32 {
        let mut r = self.eval(v);
        for (&a, [gx, gy, gz, gw]) in values.iter().zip(gradients) {
            let g = v[0] * gx + v[1] * gy + v[2] * gz + gw;
            r += a * (a * self.w - 2.0 * g);
        }
        r.abs()
    }

    fn from_plane([a, b, c]: Vec3, d: f32, w: f32) -> Self {
        let (aw, bw, cw, dw) = (a * w, b * w, c * w, d * w);
        Self {
            a00: a * aw,
            a11: b * bw,
            a22: c * cw,
            a10: a * bw,
            a20: a * cw,
            a21: b * cw,
            b: [a * dw, b * dw, c * dw],
            c: d * dw,
            w,
        }
    }

    fn from_point([x, y, z]: Vec3, w: f32) -> Self {
        Self {
            a00: w,
            a11: w,
            a22: w,
            b: [-x * w, -y * w, -z * w],
            c: (x * x + y * y + z * z) * w,
            w,
            ..Self::default()
        }
    }

    fn from_triangle([p0, p1, p2]: [Vec3; 3], weight: f32) -> Self {
        let (normal, area) = normalize(cross(sub(p1, p0), sub(p2, p0)));
        // the root makes the error scale linearly
        Self::from_plane(normal, -dot(normal, p0), area.sqrt() * weight)
    }

    /// The plane through the edge `p0`, `p1` that is upright on the triangle.
    fn from_triangle_edge([p0, p1, p2]: [Vec3; 3], weight: f32) -> Self {
        let (p10, p20) = (sub(p1, p0), sub(p2, p0));
        let length_squared = dot(p10, p10);
        let projection = dot(p20, p10);
        let along = [0, 1, 2].map(|i| p20[i] * length_squared - p10[i] * projection);
        let (normal, _) = normalize(along);
        Self::from_plane(normal, -dot(normal, p0), length_squared.sqrt() * weight)
    }

    /// `quadricFromAttributes()`: the square of how far the attributes are
    /// from those that the triangle has at a position.
    fn from_attributes([p0, p1, p2]: [Vec3; 3], values: [&[f32]; 3]) -> (Self, Vec<Gradient>) {
        let (v0, v1) = (sub(p1, p0), sub(p2, p0));
        let normal = cross(v0, v1);
        let w = dot(normal, normal).sqrt() * 0.5;

        // the derivatives of the barycentric coordinates
        let (d00, d01, d11) = (dot(v0, v0), dot(v0, v1), dot(v1, v1));
        let denominator = d00 * d11 - d01 * d01;
        let inverse = if denominator == 0.0 {
            0.0
        } else {
            1.0 / denominator
        };
        let g1 = [0, 1, 2].map(|i| (d11 * v0[i] - d01 * v1[i]) * inverse);
        let g2 = [0, 1, 2].map(|i| (d00 * v1[i] - d01 * v0[i]) * inverse);

        let mut q = Self {
            w,
            ..Self::default()
        };
        let mut gradients = Vec::with_capacity(values[0].len());
        for ((&a0, &a1), &a2) in values[0].iter().zip(values[1]).zip(values[2]) {
            let [gx, gy, gz] = [0, 1, 2].map(|i| g1[i] * (a1 - a0) + g2[i] * (a2 - a0));
            let gw = a0 - p0[0] * gx - p0[1] * gy - p0[2] * gz;
            q.a00 += w * (gx * gx);
            q.a11 += w * (gy * gy);
            q.a22 += w * (gz * gz);
            q.a10 += w * (gy * gx);
            q.a20 += w * (gz * gx);
            q.a21 += w * (gz * gy);
            q.b[0] += w * (gx * gw);
            q.b[1] += w * (gy * gw);
            q.b[2] += w * (gz * gw);
            q.c += w * (gw * gw);
            gradients.push([w * gx, w * gy, w * gz, w * gw]);
        }
        (q, gradients)
    }
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The unit vector and the length.
fn normalize(v: Vec3) -> (Vec3, f32) {
    let length = dot(v, v).sqrt();
    if length > 0.0 {
        (v.map(|c| c / length), length)
    } else {
        (v, length)
    }
}

/// Pulls a vertex to where it is, for numerical stability.
const POINT_WEIGHT: f32 = 1e-7;
/// Counts twice, as a seam has two edges.
const SEAM_WEIGHT: f32 = 0.5;
/// Keeps a border in shape.
const BORDER_WEIGHT: f32 = 10.0;

pub(super) struct Quadrics {
    /// By position: the distance to the planes around it.
    vertices: Vec<Quadric>,
    /// By vertex: how the attributes change.
    attributes: Vec<Quadric>,
    /// `stride` per vertex.
    gradients: Vec<Gradient>,
    /// The attributes times their weights.
    values: Vec<f32>,
    stride: usize,
}

impl Quadrics {
    pub fn new(indices: &[usize], positions: &[Vec3], input: &Input, topology: &Topology) -> Self {
        let stride = input.weights.len();
        let weights = input.weights.iter().cycle();
        let mut quadrics = Self {
            vertices: vec![Quadric::default(); positions.len()],
            attributes: vec![Quadric::default(); positions.len()],
            gradients: vec![[0.0; 4]; positions.len() * stride],
            values: input
                .attributes
                .iter()
                .zip(weights)
                .map(|(a, w)| a * w)
                .collect(),
            stride,
        };

        for &triangle in indices.as_chunks::<3>().0 {
            let q = Quadric::from_triangle(triangle.map(|i| positions[i]), 1.0);
            for i in triangle {
                quadrics.vertices[topology.remap[i]].add(&q);
            }
        }
        for (i, &position) in positions.iter().enumerate() {
            if topology.remap[i] == i {
                let q = Quadric::from_point(position, quadrics.vertices[i].w * POINT_WEIGHT);
                quadrics.vertices[i].add(&q);
            }
        }
        for &triangle in indices.as_chunks::<3>().0 {
            quadrics.add_edges(triangle, positions, topology);
        }
        if stride > 0 {
            for &triangle in indices.as_chunks::<3>().0 {
                quadrics.add_attributes(triangle, positions);
            }
        }
        quadrics
    }

    /// `fillEdgeQuadrics()` for one triangle.
    fn add_edges(&mut self, triangle: [usize; 3], positions: &[Vec3], topology: &Topology) {
        for e in 0..3 {
            let [i0, i1, i2] = [0, 1, 2].map(|c| triangle[(e + c) % 3]);
            let (k0, k1) = (topology.kind[i0], topology.kind[i1]);
            if !k0.has_loop() && !k1.has_loop()
                || k0.has_loop() && topology.outgoing[i0] != Some(i1)
                || k1.has_loop() && topology.incoming[i1] != Some(i0)
            {
                continue;
            }
            let on_border = k0 == Kind::Border || k1 == Kind::Border;
            let weight = if on_border {
                BORDER_WEIGHT
            } else {
                SEAM_WEIGHT
            };
            let corners = [i0, i1, i2].map(|i| positions[i]);
            let mut q = Quadric::from_triangle_edge(corners, weight);
            // steadies the collapses along the edge; the weight counts once
            q.add(&Quadric {
                w: 0.0,
                ..Quadric::from_triangle(corners, weight)
            });
            self.vertices[topology.remap[i0]].add(&q);
            self.vertices[topology.remap[i1]].add(&q);
        }
    }

    /// `fillAttributeQuadrics()` for one triangle.
    fn add_attributes(&mut self, triangle: [usize; 3], positions: &[Vec3]) {
        let values = triangle.map(|i| self.values_of(i));
        let corners = triangle.map(|i| positions[i]);
        let (q, gradients) = Quadric::from_attributes(corners, values);
        for i in triangle {
            self.attributes[i].add(&q);
            let start = i * self.stride;
            for (g, r) in self.gradients[start..].iter_mut().zip(&gradients) {
                add_gradient(g, r);
            }
        }
    }

    fn values_of(&self, vertex: usize) -> &[f32] {
        &self.values[vertex * self.stride..(vertex + 1) * self.stride]
    }

    /// The attribute error when vertex `from` moves onto `to`.
    fn attribute_error(&self, from: usize, to: usize, positions: &[Vec3]) -> f32 {
        let gradients = &self.gradients[from * self.stride..(from + 1) * self.stride];
        self.attributes[from].attribute_error(gradients, positions[to], self.values_of(to))
    }

    /// `rankEdgeCollapses()`: the error, in the direction where it is less.
    pub fn rank(&self, collapse: &mut Collapse, positions: &[Vec3], topology: &Topology) {
        let (i0, i1) = (collapse.from, collapse.to);
        let error =
            |from: usize, to: usize| self.vertices[topology.remap[from]].error(positions[to]);
        let mut forward = error(i0, i1);
        let mut backward = if collapse.bidirectional {
            error(i1, i0)
        } else {
            f32::MAX
        };

        if self.stride > 0 {
            let mut add = |from: usize, to: usize| {
                forward += self.attribute_error(from, to, positions);
                if collapse.bidirectional {
                    backward += self.attribute_error(to, from, positions);
                }
            };
            add(i0, i1);
            if topology.kind[i0] == Kind::Seam {
                let (s0, s1) = topology.seam_pair(i0, i1);
                add(s0, s1);
            }
        }

        collapse.error = forward;
        if backward < forward {
            collapse.error = backward;
            if collapse.bidirectional {
                (collapse.from, collapse.to) = (i1, i0);
            }
        }
    }

    /// `updateQuadrics()`: adds those of each vertex to where it moved.
    pub fn update(&mut self, collapsed: &[usize], remap: &[usize]) {
        for (from, &to) in collapsed.iter().enumerate() {
            if from == to {
                continue;
            }
            // the first vertex of a position moves if any of them does
            if remap[from] == from {
                let q = self.vertices[from];
                self.vertices[remap[to]].add(&q);
            }
            if self.stride > 0 {
                let q = self.attributes[from];
                self.attributes[to].add(&q);
                for k in 0..self.stride {
                    let g = self.gradients[from * self.stride + k];
                    add_gradient(&mut self.gradients[to * self.stride + k], &g);
                }
            }
        }
    }
}

fn add_gradient(g: &mut Gradient, r: &Gradient) {
    for (g, r) in g.iter_mut().zip(r) {
        *g += r;
    }
}
