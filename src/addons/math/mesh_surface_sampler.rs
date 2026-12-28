//! Port of `three.js/examples/jsm/math/MeshSurfaceSampler.js`.

use std::rc::Rc;

use crate::addons::geometry_access::{corner_vertices, cpu_attribute};
use crate::core::{BufferAttribute, BufferGeometry};
use crate::math::{Color, Triangle, Vector2, Vector3};

/// `MeshSurfaceSampler` — weighted random points on a geometry's surface.
///
/// Sampling is `O(log n)` in the number of faces, after an `O(n)`
/// [`build`](Self::build).
#[derive(Clone, Debug)]
pub struct MeshSurfaceSampler {
    geometry: Rc<BufferGeometry>,
    weight_attribute: Option<String>,
    /// The vertices of each face.
    faces: Vec<[usize; 3]>,
    /// Cumulative face weight, by face.
    distribution: Vec<f32>,
}

/// What [`MeshSurfaceSampler::sample`] found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSample {
    /// The point, in the geometry's local space.
    pub position: Vector3,
    /// The interpolated vertex normal, or the face's without a `normal`
    /// attribute.
    pub normal: Vector3,
    /// The interpolated color, with a `color` attribute.
    pub color: Option<Color>,
    /// The interpolated uv, with a `uv` attribute.
    pub uv: Option<Vector2>,
}

impl MeshSurfaceSampler {
    /// `new MeshSurfaceSampler( mesh )`, from the mesh's geometry — the only
    /// part of the mesh three.js reads. Call [`build`](Self::build) before
    /// sampling.
    pub fn new(geometry: Rc<BufferGeometry>) -> Self {
        Self {
            geometry,
            weight_attribute: None,
            faces: Vec::new(),
            distribution: Vec::new(),
        }
    }

    /// `MeshSurfaceSampler.setWeightAttribute( name )` — the vertex attribute
    /// whose first component weighs each face, on top of its area. `None`
    /// weighs by area alone. Takes effect at the next [`build`](Self::build).
    pub fn set_weight_attribute(&mut self, name: Option<&str>) -> &mut Self {
        self.weight_attribute = name.map(str::to_string);
        self
    }

    /// `MeshSurfaceSampler.build()` — prepares the distribution. Call it again
    /// after changing the geometry or the weights.
    pub fn build(&mut self) -> &mut Self {
        self.faces.clear();
        self.distribution.clear();

        let geometry = &self.geometry;
        let (Some(position), Some(corners)) = (
            cpu_attribute(geometry, "position"),
            corner_vertices(geometry),
        ) else {
            return self;
        };
        let weights = self
            .weight_attribute
            .as_deref()
            .and_then(|name| cpu_attribute(geometry, name));

        self.faces = corners.as_chunks::<3>().0.to_vec();
        let mut cumulative_total = 0.0;
        for face in &self.faces {
            let weight = weights.map_or(1.0, |weights| {
                let [a, b, c] = face.map(|i| weights.get_x(i));
                a + b + c
            });
            // three.js stores the weights in a Float32Array
            let face_weight = (weight * triangle(position, face).get_area()) as f32;
            cumulative_total += face_weight as f64;
            self.distribution.push(cumulative_total as f32);
        }
        self
    }

    /// `MeshSurfaceSampler.sample( targetPosition, targetNormal, targetColor,
    /// targetUV )` — a random point on the surface.
    ///
    /// `random` gives numbers in `0..1`, where three.js has
    /// `setRandomGenerator()` and `Math.random`. `None` when no face is found. A single
    /// face is selected even when its weight is zero, as in three.js.
    pub fn sample(&self, random: &mut dyn FnMut() -> f64) -> Option<SurfaceSample> {
        let cumulative_total = *self.distribution.last()? as f64;
        let face = self.binary_search(random() * cumulative_total)?;
        self.sample_face(&self.faces[face], random)
    }

    /// `_binarySearch( x )`.
    fn binary_search(&self, x: f64) -> Option<usize> {
        let dist = &self.distribution;
        let mut start = 0;
        let mut end = dist.len();
        while start < end {
            // three.js's `ceil( ( start + end ) / 2 )` of an inclusive end
            let mid = (start + end) / 2;
            if mid == 0 || (dist[mid - 1] as f64 <= x && dist[mid] as f64 > x) {
                return Some(mid);
            } else if x < dist[mid] as f64 {
                end = mid;
            } else {
                start = mid + 1;
            }
        }
        None
    }

    /// `_sampleFace()`.
    fn sample_face(
        &self,
        face: &[usize; 3],
        random: &mut dyn FnMut() -> f64,
    ) -> Option<SurfaceSample> {
        let mut u = random();
        let mut v = random();
        if u + v > 1.0 {
            u = 1.0 - u;
            v = 1.0 - v;
        }
        let mix = |triangle: &Triangle| {
            let mut target = Vector3::new(0.0, 0.0, 0.0);
            target
                .add_scaled_vector(&triangle.a, u)
                .add_scaled_vector(&triangle.b, v)
                .add_scaled_vector(&triangle.c, 1.0 - (u + v));
            target
        };

        let geometry = &self.geometry;
        let positions = triangle(cpu_attribute(geometry, "position")?, face);
        let normal = match cpu_attribute(geometry, "normal") {
            Some(normals) => mix(&triangle(normals, face)).normalized(),
            None => positions.get_normal(),
        };
        let color = cpu_attribute(geometry, "color").map(|colors| {
            let color = mix(&triangle(colors, face));
            Color::new(color.x, color.y, color.z)
        });
        let uv = cpu_attribute(geometry, "uv").map(|uvs| {
            let [a, b, c] = face.map(|i| Vector2::new(uvs.get_x(i), uvs.get_y(i)));
            let mut target = Vector2::new(0.0, 0.0);
            target
                .add_scaled_vector(&a, u)
                .add_scaled_vector(&b, v)
                .add_scaled_vector(&c, 1.0 - (u + v));
            target
        });

        Some(SurfaceSample {
            position: mix(&positions),
            normal,
            color,
            uv,
        })
    }
}

fn triangle(attribute: &BufferAttribute, face: &[usize; 3]) -> Triangle {
    let [a, b, c] = face.map(|i| attribute.get_vector3(i));
    Triangle::new(a, b, c)
}
