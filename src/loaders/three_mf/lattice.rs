//! The beam lattice extension: beams as cylinders, their joints as spheres.

use std::f64::consts::PI;
use std::rc::Rc;

use super::build::default_material;
use super::error;
use super::model::{float, integer};
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::geometries::{cylinder_geometry_full, sphere_geometry};
use crate::loaders::xml::XmlElement;
use crate::math::math_utils::js_max;
use crate::math::{Matrix4, Quaternion, Vector3};
use crate::objects::Mesh;

const NAMESPACE: &str = "http://schemas.microsoft.com/3dmanufacturing/beamlattice/2017/02";
const BALLS_NAMESPACE: &str =
    "http://schemas.microsoft.com/3dmanufacturing/beamlattice/balls/2020/07";
const RADIAL_SEGMENTS: usize = 8;
const SPHERE_HEIGHT_SEGMENTS: usize = 6;

struct Beam {
    ends: [f64; 2],
    /// `r1` and `r2`.
    radii: [Option<f64>; 2],
}

/// `parseBeamLatticeNode()`'s result.
pub(super) struct Lattice {
    radius: f64,
    min_length: f64,
    /// Whether the beams end in spheres rather than flat.
    is_round: bool,
    has_all_balls: bool,
    ball_radius: f64,
    beams: Vec<Beam>,
    /// The vertex and radius of each ball.
    balls: Vec<(f64, Option<f64>)>,
}

/// `element.getElementsByTagNameNS( namespace, name )`.
fn select<'a>(
    element: &'a XmlElement,
    namespace: &'a str,
    name: &'a str,
) -> impl Iterator<Item = &'a Rc<XmlElement>> {
    let descendants = element.descendants().into_iter();
    descendants.filter(move |child| {
        child.local_name() == name && child.namespace.as_deref() == Some(namespace)
    })
}

fn optional(element: &XmlElement, name: &str) -> Option<f64> {
    element.attribute(name).map(|_| float(element, name))
}

/// `position.fromArray( vertices, index * 3 )`.
fn vertex(vertices: &[f32], index: f64) -> Vector3 {
    let at = |axis: f64| super::build::at(vertices, index * 3.0 + axis);
    Vector3::new(at(0.0), at(1.0), at(2.0))
}

/// The greatest radius of each vertex, in the order they were first given one.
#[derive(Default)]
struct Spheres {
    list: Vec<(f64, f64)>,
    positions: std::collections::HashMap<u64, usize>,
}

impl Spheres {
    fn add(&mut self, vertex: f64, radius: f64) {
        // `Map` keys: 0 is -0.
        let key = (vertex + 0.0).to_bits();
        if let Some(&i) = self.positions.get(&key) {
            let known = self.list[i].1;
            let known = if known.is_nan() { 0.0 } else { known };
            self.list[i].1 = js_max(radius, known);
        } else {
            self.positions.insert(key, self.list.len());
            self.list.push((vertex, js_max(radius, 0.0)));
        }
    }
}

/// `mergeGeometries()` of indexed geometries with the same attributes.
#[derive(Default)]
struct Merged {
    attributes: [Vec<f32>; ATTRIBUTES.len()],
    index: Vec<u32>,
}

/// What `CylinderGeometry` and `SphereGeometry` have, with its item size.
const ATTRIBUTES: [(&str, usize); 3] = [("position", 3), ("normal", 3), ("uv", 2)];

impl Merged {
    fn add(&mut self, geometry: &BufferGeometry) {
        let first = (self.attributes[0].len() / ATTRIBUTES[0].1) as u32;
        for (merged, (name, _)) in self.attributes.iter_mut().zip(ATTRIBUTES) {
            let attribute = geometry.get_attribute(name).expect("the shape has it");
            merged.extend_from_slice(&attribute.array());
        }
        let index = geometry.index.as_ref().expect("the shape is indexed");
        let corners = (0..index.count()).map(|i| index.get_x(i) as u32);
        self.index.extend(corners.map(|corner| first + corner));
    }

    fn build(self) -> Result<BufferGeometry, Error> {
        if self.index.is_empty() {
            return Err(error("a beam lattice has nothing to draw"));
        }
        let mut geometry = BufferGeometry::new();
        geometry.set_index(&self.index);
        for ((name, size), values) in ATTRIBUTES.into_iter().zip(self.attributes) {
            geometry.set_attribute(name, BufferAttribute::new(values, size));
        }
        Ok(geometry)
    }
}

impl Lattice {
    /// The first `<beamlattice>` of a mesh.
    pub fn find(mesh: &XmlElement) -> Option<Self> {
        let element = select(mesh, NAMESPACE, "beamlattice").next()?;
        // A `clippingmode` is ignored, as in three.
        let ball = |name: &str| element.attribute_ns(BALLS_NAMESPACE, name);
        let beams = select(element, NAMESPACE, "beam").map(|beam| Beam {
            ends: [integer(beam, "v1"), integer(beam, "v2")],
            radii: [optional(beam, "r1"), optional(beam, "r2")],
        });
        let balls = select(element, BALLS_NAMESPACE, "ball")
            .map(|ball| (integer(ball, "vindex"), optional(ball, "r")));
        Some(Self {
            radius: float(element, "radius"),
            min_length: float(element, "minlength"),
            is_round: element.attribute("cap") != Some("butt"),
            has_all_balls: ball("ballmode") == Some("all"),
            ball_radius: ball("ballradius")
                .map_or(f64::NAN, crate::loaders::obj_loader::parse_float),
            beams: beams.collect(),
            balls: balls.collect(),
        })
    }

    /// `buildLatticeMesh( meshData )`.
    pub fn build(&self, vertices: &[f32]) -> Result<ObjectRef, Error> {
        let mut merged = Merged::default();
        let mut spheres = Spheres::default();
        for beam in &self.beams {
            let [start, end] = beam.ends.map(|index| vertex(vertices, index));
            let length = start.distance_to(&end);
            if length < self.min_length {
                continue;
            }
            let start_radius = beam.radii[0].unwrap_or(self.radius);
            let end_radius = beam.radii[1].unwrap_or(start_radius);
            let mut geometry = cylinder_geometry_full(
                end_radius,
                start_radius,
                length,
                RADIAL_SEGMENTS,
                1,
                self.is_round,
                0.0,
                2.0 * PI,
            );
            let mut direction = Vector3::ZERO;
            direction.sub_vectors(&end, &start).divide_scalar(length);
            let mut quaternion = Quaternion::default();
            quaternion.set_from_unit_vectors(&Vector3::new(0.0, 1.0, 0.0), &direction);
            let mut matrix = Matrix4::identity();
            matrix.make_rotation_from_quaternion(&quaternion);
            let mut middle = start;
            middle.add(&end).multiply_scalar(0.5);
            matrix.set_position(middle.x, middle.y, middle.z);
            geometry.apply_matrix4(&matrix);
            merged.add(&geometry);

            if self.is_round {
                spheres.add(beam.ends[0], start_radius);
                spheres.add(beam.ends[1], end_radius);
            }
            if self.has_all_balls {
                spheres.add(beam.ends[0], self.ball_radius);
                spheres.add(beam.ends[1], self.ball_radius);
            }
        }
        for &(index, radius) in &self.balls {
            spheres.add(index, radius.unwrap_or(self.ball_radius));
        }
        for (index, radius) in spheres.list {
            let mut geometry = sphere_geometry(radius, RADIAL_SEGMENTS, SPHERE_HEIGHT_SEGMENTS);
            let center = vertex(vertices, index);
            geometry.translate(center.x, center.y, center.z);
            merged.add(&geometry);
        }
        let geometry = merged.build()?;
        let mut material = default_material();
        material.flat_shading = false;
        Ok(Mesh::new(Rc::new(geometry), material))
    }
}
