//! Port of `three.js/examples/jsm/misc/ConvexObjectBreaker.js`.

use std::f64::consts::PI;
use std::rc::Rc;

use serde_json::{json, Value};

use crate::addons::geometries::convex_geometry;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::math::{Line3, Matrix4, Plane, Vector3};
use crate::objects::Mesh;
use crate::Error;

fn require_attribute<'a>(
    geometry: &'a BufferGeometry,
    name: &'static str,
    operation: &'static str,
) -> Result<&'a BufferAttribute, Error> {
    geometry
        .get_attribute(name)
        .ok_or_else(|| Error::InvalidGeometry {
            operation,
            reason: format!("geometry must have a \"{name}\" attribute"),
        })
}

fn corner_vertices(geometry: &BufferGeometry) -> Option<Vec<usize>> {
    let position = geometry.get_attribute("position")?;
    let count = position.count();
    match &geometry.index {
        Some(index) => (0..index.count())
            .map(|i| {
                let vertex = index.get_x(i);
                (vertex < count).then_some(vertex)
            })
            .collect(),
        None => Some((0..count).collect()),
    }
}

/// `ConvexObjectBreaker` — cuts convex meshes into convex pieces.
///
/// Use [`prepare_breakable_object`](Self::prepare_breakable_object) on a mesh,
/// then [`subdivide_by_impact`](Self::subdivide_by_impact) to break it. The
/// pieces are breakable objects themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConvexObjectBreaker {
    /// `minSizeForBreak` — a piece at least this wide can break again.
    pub min_size_for_break: f64,
    /// `smallDelta` — the distance below which points count as coplanar.
    pub small_delta: f64,
}

impl Default for ConvexObjectBreaker {
    fn default() -> Self {
        Self {
            min_size_for_break: 1.4,
            small_delta: 0.0001,
        }
    }
}

/// The physics state three.js keeps in a breakable object's `userData`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakableData {
    /// `userData.mass`.
    pub mass: f64,
    /// `userData.velocity`.
    pub velocity: Vector3,
    /// `userData.angularVelocity`.
    pub angular_velocity: Vector3,
    /// `userData.breakable`.
    pub breakable: bool,
}

/// The pieces of one [`cut_by_plane`](ConvexObjectBreaker::cut_by_plane).
#[derive(Clone, Default)]
pub struct CutPieces {
    /// `output.object1` — the piece on the plane's negative side.
    pub object1: Option<ObjectRef>,
    /// `output.object2` — the piece on the plane's positive side.
    pub object2: Option<ObjectRef>,
}

/// The points of one side, and the piece they make.
#[derive(Default)]
struct Side {
    points: Vec<Vector3>,
}

/// Which side of the cut a point is on.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Negative,
    Positive,
    Coplanar,
}

/// `subdivideByImpact()`'s arguments and what it has produced.
struct Impact<'a> {
    object_position: Vector3,
    point: Vector3,
    normal: Vector3,
    max_radial_iterations: u32,
    max_total_iterations: u32,
    random: &'a mut dyn FnMut() -> f64,
    debris: Vec<ObjectRef>,
}

impl BreakableData {
    /// Reads what
    /// [`prepare_breakable_object`](ConvexObjectBreaker::prepare_breakable_object)
    /// wrote to `object.user_data`.
    pub fn of(object: &ObjectRef) -> Option<Self> {
        let object = object.borrow();
        let vector = |key: &str| {
            let component = |i: usize| object.user_data.get(key)?.get(i)?.as_f64();
            Some(Vector3::new(component(0)?, component(1)?, component(2)?))
        };
        Some(Self {
            mass: object.user_data.get("mass")?.as_f64()?,
            velocity: vector("velocity")?,
            angular_velocity: vector("angularVelocity")?,
            breakable: object.user_data.get("breakable")?.as_bool()?,
        })
    }
}

impl ConvexObjectBreaker {
    /// `new ConvexObjectBreaker( minSizeForBreak, smallDelta )`.
    pub fn new(min_size_for_break: f64, small_delta: f64) -> Self {
        Self {
            min_size_for_break,
            small_delta,
        }
    }

    /// `ConvexObjectBreaker.prepareBreakableObject( object, mass, velocity,
    /// angularVelocity, breakable )` — stores `data` in `object.user_data`,
    /// the vectors as `[ x, y, z ]`.
    ///
    /// `object` must be a convex mesh, and `data.mass` greater than 0.
    pub fn prepare_breakable_object(&self, object: &ObjectRef, data: &BreakableData) {
        let mut object = object.borrow_mut();
        let entries: [(&str, Value); 4] = [
            ("mass", json!(data.mass)),
            ("velocity", json!(data.velocity.to_array())),
            ("angularVelocity", json!(data.angular_velocity.to_array())),
            ("breakable", json!(data.breakable)),
        ];
        for (key, value) in entries {
            object.user_data.insert(key.to_string(), value);
        }
    }

    /// `ConvexObjectBreaker.subdivideByImpact( object, pointOfImpact, normal,
    /// maxRadialIterations, maxRandomIterations )` — breaks `object` around
    /// the impact and returns the pieces. `object` itself is not changed.
    ///
    /// `random` gives numbers in `0..1`, where three.js calls `Math.random()`.
    ///
    /// # Errors
    ///
    /// As [`cut_by_plane`](Self::cut_by_plane).
    pub fn subdivide_by_impact(
        &self,
        object: &ObjectRef,
        point_of_impact: &Vector3,
        normal: &Vector3,
        max_radial_iterations: u32,
        max_random_iterations: u32,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Vec<ObjectRef>, Error> {
        let object_position = object.borrow().position;
        let mut impact = Impact {
            object_position,
            point: *point_of_impact,
            normal: *normal,
            max_radial_iterations,
            max_total_iterations: max_random_iterations + max_radial_iterations,
            random,
            debris: Vec::new(),
        };
        self.subdivide_radial(&mut impact, object, 0.0, 2.0 * PI, 0)?;
        Ok(impact.debris)
    }

    fn subdivide_radial(
        &self,
        impact: &mut Impact,
        sub_object: &ObjectRef,
        start_angle: f64,
        end_angle: f64,
        num_iterations: u32,
    ) -> Result<(), Error> {
        /// How much likelier each iteration makes it that a piece is done.
        const STOP_CHANCE_PER_ITERATION: f64 = 0.05;

        if (impact.random)() < num_iterations as f64 * STOP_CHANCE_PER_ITERATION
            || num_iterations > impact.max_total_iterations
        {
            impact.debris.push(sub_object.clone());
            return Ok(());
        }

        let mut plane = Plane::default();
        let mut angle = PI;
        let mut above_impact = impact.point;
        above_impact.add(&impact.normal);

        if num_iterations == 0 {
            plane.set_from_coplanar_points(&impact.point, &impact.object_position, &above_impact);
        } else if num_iterations <= impact.max_radial_iterations {
            angle = (end_angle - start_angle) * (0.2 + 0.6 * (impact.random)()) + start_angle;

            // rotate the plane at the impact point around the normal
            let mut rotated = impact.object_position;
            rotated
                .sub(&impact.point)
                .apply_axis_angle(&impact.normal, angle)
                .add(&impact.point);
            plane.set_from_coplanar_points(&impact.point, &above_impact, &rotated);
        } else {
            let half_turn = 0.5 * (num_iterations & 1) as f64;
            angle = (half_turn + 0.2 * (2.0 - (impact.random)())) * PI;

            // rotate the plane at the object's position around the normal
            let position = sub_object.borrow().position;
            let mut rotated = impact.point;
            rotated
                .sub(&position)
                .apply_axis_angle(&impact.normal, angle)
                .add(&position);
            let mut above = impact.normal;
            above.add(&position);
            plane.set_from_coplanar_points(&position, &above, &rotated);
        }

        let pieces = self.cut_by_plane(sub_object, &plane)?;
        if let Some(object1) = &pieces.object1 {
            self.subdivide_radial(impact, object1, start_angle, angle, num_iterations + 1)?;
        }
        if let Some(object2) = &pieces.object2 {
            self.subdivide_radial(impact, object2, angle, end_angle, num_iterations + 1)?;
        }
        Ok(())
    }

    /// `ConvexObjectBreaker.cutByPlane( object, plane, output )` — the two
    /// pieces of `object`, or one when `plane` misses it. `plane` is in the
    /// space of `object`'s parent.
    ///
    /// A piece needs more than four points; a smaller one is `None`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidGeometry`] when `object` has no geometry with positions
    /// and normals the CPU can read, or was not prepared with
    /// [`prepare_breakable_object`](Self::prepare_breakable_object).
    pub fn cut_by_plane(&self, object: &ObjectRef, plane: &Plane) -> Result<CutPieces, Error> {
        const OPERATION: &str = "ConvexObjectBreaker.cutByPlane()";
        let invalid = |reason: &str| Error::InvalidGeometry {
            operation: OPERATION,
            reason: reason.to_string(),
        };
        let data = BreakableData::of(object)
            .ok_or_else(|| invalid("object must be prepared with prepareBreakableObject()"))?;
        let geometry = object
            .borrow()
            .geometry()
            .map(Rc::clone)
            .ok_or_else(|| invalid("object must have a geometry"))?;
        let position = require_attribute(&geometry, "position", OPERATION)?;
        let normal = require_attribute(&geometry, "normal", OPERATION)?;
        let corners = corner_vertices(&geometry)
            .ok_or_else(|| invalid("the index must be CPU-readable and within range"))?;
        let faces = corners.as_chunks::<3>().0;

        let num_points = position.count();
        let mut segments = vec![false; num_points * num_points];
        let normals = normal.data();
        self.mark_coplanar_edges(faces, num_points, &mut segments, |i| {
            if i < normals.len() {
                normals.get(i)
            } else {
                f64::NAN
            }
        });

        // the plane in the object's local space
        let local_plane = {
            let mut object = object.borrow_mut();
            object.update_matrix();
            Self::transform_plane_to_local_space(plane, &object.matrix)
        };

        let mut negative = Side::default();
        let mut positive = Side::default();
        for &[a, b, c] in faces {
            for (i0, i1) in [(a, b), (b, c), (c, a)] {
                // processed in another face
                if segments[i0 * num_points + i1] {
                    continue;
                }
                segments[i0 * num_points + i1] = true;
                segments[i1 * num_points + i0] = true;

                let (p0, p1) = (position.get_vector3(i0), position.get_vector3(i1));
                let marks = [p0, p1].map(|point| {
                    let distance = local_plane.distance_to_point(&point);
                    if distance > self.small_delta {
                        positive.points.push(point);
                        Mark::Positive
                    } else if distance < -self.small_delta {
                        negative.points.push(point);
                        Mark::Negative
                    } else {
                        negative.points.push(point);
                        positive.points.push(point);
                        Mark::Coplanar
                    }
                });

                if matches!(
                    marks,
                    [Mark::Negative, Mark::Positive] | [Mark::Positive, Mark::Negative]
                ) {
                    // the points are on opposite sides, so this always hits
                    if let Some(point) = local_plane.intersect_line(&Line3::new(p0, p1), None) {
                        negative.points.push(point);
                        positive.points.push(point);
                    }
                }
            }
        }

        // very fast and imprecise
        let piece_mass = data.mass * 0.5;
        let piece = |side: Side| self.make_piece(side, object, &data, piece_mass);
        Ok(CutPieces {
            object1: piece(negative),
            object2: piece(positive),
        })
    }

    /// Marks the edges shared by coplanar faces, which are not edges of the
    /// solid.
    ///
    /// three.js reads a normal as `( n, n + 1, n + 2 )` with `n = normals[ a ]`
    /// — its index arithmetic is outside the brackets. Kept, so the pieces
    /// match.
    fn mark_coplanar_edges(
        &self,
        faces: &[[usize; 3]],
        num_points: usize,
        segments: &mut [bool],
        normal_value: impl Fn(usize) -> f64,
    ) {
        let face_normal = |face: &[usize; 3]| {
            let n = normal_value(face[0]);
            Vector3::new(n, n + 1.0, n + 2.0)
        };
        let mut mark = |i: usize, j: usize| {
            segments[i * num_points + j] = true;
            segments[j * num_points + i] = true;
        };

        for (i, face1) in faces.iter().enumerate() {
            let [a1, b1, c1] = *face1;
            let n0 = face_normal(face1);
            for face2 in &faces[i + 1..] {
                let coplanar = 1.0 - n0.dot(&face_normal(face2)) < self.small_delta;
                if !coplanar {
                    continue;
                }
                match (face2.contains(&a1), face2.contains(&b1)) {
                    (true, true) => mark(a1, b1),
                    (true, false) => mark(c1, a1),
                    (false, true) => mark(c1, b1),
                    (false, false) => {}
                }
            }
        }
    }

    /// One side's mesh, centred on its points; `None` with too few of them.
    fn make_piece(
        &self,
        mut side: Side,
        object: &ObjectRef,
        data: &BreakableData,
        mass: f64,
    ) -> Option<ObjectRef> {
        /// A solid needs more points than this.
        const MAX_FLAT_POINTS: usize = 4;
        if side.points.len() <= MAX_FLAT_POINTS {
            return None;
        }

        // center of mass, again fast and imprecise
        let mut center = Vector3::new(0.0, 0.0, 0.0);
        for point in &side.points {
            center.add(point);
        }
        center.divide_scalar(side.points.len() as f64);

        let mut radius: f64 = 0.0;
        for point in &mut side.points {
            point.sub(&center);
            radius = radius.max(point.x).max(point.y).max(point.z);
        }

        let object = object.borrow();
        center.add(&object.position);

        let geometry = Rc::new(convex_geometry(&side.points));
        let materials = object.payload.material_array();
        let piece = if materials.is_empty() {
            Mesh::new(geometry, object.material().cloned())
        } else {
            Mesh::with_materials(geometry, materials.to_vec())
        };
        {
            let mut piece = piece.borrow_mut();
            piece.position = center;
            piece.quaternion = object.quaternion;
            piece.sync_rotation_from_quaternion();
        }
        self.prepare_breakable_object(
            &piece,
            &BreakableData {
                mass,
                breakable: 2.0 * radius > self.min_size_for_break,
                ..*data
            },
        );
        Some(piece)
    }

    /// `ConvexObjectBreaker.transformFreeVector( v, m )` — `v` as a direction,
    /// by an orthogonal matrix.
    pub fn transform_free_vector(v: &Vector3, m: &Matrix4) -> Vector3 {
        let e = &m.elements;
        Vector3::new(
            e[0] * v.x + e[4] * v.y + e[8] * v.z,
            e[1] * v.x + e[5] * v.y + e[9] * v.z,
            e[2] * v.x + e[6] * v.y + e[10] * v.z,
        )
    }

    /// `ConvexObjectBreaker.transformFreeVectorInverse( v, m )`.
    pub fn transform_free_vector_inverse(v: &Vector3, m: &Matrix4) -> Vector3 {
        let e = &m.elements;
        Vector3::new(
            e[0] * v.x + e[1] * v.y + e[2] * v.z,
            e[4] * v.x + e[5] * v.y + e[6] * v.z,
            e[8] * v.x + e[9] * v.y + e[10] * v.z,
        )
    }

    /// `ConvexObjectBreaker.transformTiedVectorInverse( v, m )` — `v` as a
    /// point. Like three.js it subtracts the translation without rotating it,
    /// so it inverts `m` only when `m` does not both rotate and translate.
    pub fn transform_tied_vector_inverse(v: &Vector3, m: &Matrix4) -> Vector3 {
        let e = &m.elements;
        Vector3::new(
            e[0] * v.x + e[1] * v.y + e[2] * v.z - e[12],
            e[4] * v.x + e[5] * v.y + e[6] * v.z - e[13],
            e[8] * v.x + e[9] * v.y + e[10] * v.z - e[14],
        )
    }

    /// `ConvexObjectBreaker.transformPlaneToLocalSpace( plane, m, resultPlane
    /// )`.
    pub fn transform_plane_to_local_space(plane: &Plane, m: &Matrix4) -> Plane {
        let reference_point = Self::transform_tied_vector_inverse(&plane.coplanar_point(), m);
        let normal = Self::transform_free_vector_inverse(&plane.normal, m);
        Plane::new(normal, -reference_point.dot(&normal))
    }
}
