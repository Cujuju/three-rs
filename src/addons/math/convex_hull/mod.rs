//! Port of `three.js/examples/jsm/math/ConvexHull.js`.

mod builder;
mod vertex_list;

use crate::addons::geometry_access::cpu_attribute;
use crate::core::ObjectRef;
use crate::math::{Ray, Triangle, Vector3};
use builder::Builder;

/// The algorithm needs at least four points.
const MIN_POINTS: usize = 4;

/// `ConvexHull` — the convex hull of a point set, by the Quickhull algorithm.
///
/// three.js links `Face`, `HalfEdge` and `VertexNode` objects to each other.
/// Here they are indices: a [`HalfEdge`] names an edge of
/// [`faces`](Self::faces), and [`tail`](Self::tail) / [`head`](Self::head) are
/// indices into [`vertices`](Self::vertices).
#[derive(Clone, Debug)]
pub struct ConvexHull {
    tolerance: f64,
    faces: Vec<Face>,
    vertices: Vec<Vector3>,
}

/// `Face` — a triangle of a [`ConvexHull`], counter-clockwise seen from
/// outside.
#[derive(Clone, Debug)]
pub struct Face {
    /// `Face.normal`.
    pub normal: Vector3,
    /// `Face.midpoint`.
    pub midpoint: Vector3,
    /// `Face.area`.
    pub area: f64,
    /// `Face.constant` — signed distance from the face to the origin.
    pub constant: f64,
    /// The head vertex of each of the three half edges.
    heads: [usize; 3],
    twins: [HalfEdge; 3],
}

/// `HalfEdge` — one directed edge of a face. `face.getEdge( i )` is
/// [`HalfEdge::new`]`( face, i )`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HalfEdge {
    /// Index into [`ConvexHull::faces`].
    pub face: usize,
    /// `0..3`, in winding order.
    pub edge: usize,
}

impl HalfEdge {
    /// Edge `edge` of face `face`; `edge` wraps around the triangle.
    pub fn new(face: usize, edge: usize) -> Self {
        Self {
            face,
            edge: edge % 3,
        }
    }

    /// `HalfEdge.next`.
    pub fn next(self) -> Self {
        Self::new(self.face, self.edge + 1)
    }

    /// `HalfEdge.prev`.
    pub fn prev(self) -> Self {
        Self::new(self.face, self.edge + 2)
    }
}

impl Face {
    /// `Face.create( a, b, c )`: the half edges' heads are `a`, `b` and `c`.
    fn new(vertices: &[Vector3], heads: [usize; 3]) -> Self {
        // `Face.compute()` starts at the first edge's tail, which is `c`.
        let [a, b, c] = heads.map(|i| vertices[i]);
        let triangle = Triangle::new(c, a, b);
        let normal = triangle.get_normal();
        let midpoint = triangle.get_midpoint();
        Self {
            normal,
            midpoint,
            area: triangle.get_area(),
            constant: normal.dot(&midpoint),
            heads,
            twins: [HalfEdge::default(); 3],
        }
    }

    /// `Face.distanceToPoint( point )` — signed distance to the face's plane.
    pub fn distance_to_point(&self, point: &Vector3) -> f64 {
        self.normal.dot(point) - self.constant
    }

    /// The face's vertices, as indices into [`ConvexHull::vertices`], in the
    /// order of its half edges.
    pub fn vertices(&self) -> [usize; 3] {
        self.heads
    }
}

impl Default for ConvexHull {
    fn default() -> Self {
        Self::new()
    }
}

impl ConvexHull {
    /// `new ConvexHull()`: an empty hull.
    pub fn new() -> Self {
        Self {
            tolerance: -1.0,
            faces: Vec::new(),
            vertices: Vec::new(),
        }
    }

    /// `ConvexHull.tolerance` — the distance below which a point counts as on
    /// a face. `-1` until a hull is computed.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    /// `ConvexHull.faces`.
    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    /// `ConvexHull.vertices` — every input point, on the hull or not.
    pub fn vertices(&self) -> &[Vector3] {
        &self.vertices
    }

    /// `HalfEdge.head()`, as an index into [`vertices`](Self::vertices).
    pub fn head(&self, edge: HalfEdge) -> usize {
        self.faces[edge.face].heads[edge.edge]
    }

    /// `HalfEdge.tail()`, as an index into [`vertices`](Self::vertices).
    pub fn tail(&self, edge: HalfEdge) -> usize {
        self.head(edge.prev())
    }

    /// `HalfEdge.twin` — the opposite half edge, on the adjacent face.
    pub fn twin(&self, edge: HalfEdge) -> HalfEdge {
        self.faces[edge.face].twins[edge.edge]
    }

    /// `HalfEdge.length()`.
    pub fn edge_length(&self, edge: HalfEdge) -> f64 {
        self.vertices[self.tail(edge)].distance_to(&self.vertices[self.head(edge)])
    }

    /// `HalfEdge.lengthSquared()`.
    pub fn edge_length_squared(&self, edge: HalfEdge) -> f64 {
        self.vertices[self.tail(edge)].distance_to_squared(&self.vertices[self.head(edge)])
    }

    /// `ConvexHull.setFromPoints( points )`.
    ///
    /// Fewer than four points leave the hull as it was, as in three.js. Points
    /// that all lie on one line span no hull: the result has no faces, where
    /// three.js throws a `TypeError`.
    pub fn set_from_points(&mut self, points: &[Vector3]) -> &mut Self {
        if points.len() < MIN_POINTS {
            return self;
        }
        self.make_empty();
        self.vertices = points.to_vec();

        let builder = Builder::new(points);
        self.tolerance = builder.tolerance();
        self.faces = builder.compute();
        self
    }

    /// `ConvexHull.setFromObject( object )` — the hull of every vertex of
    /// `object` and its descendants, in world space.
    ///
    /// Geometries without positions the CPU can read are skipped.
    pub fn set_from_object(&mut self, object: &ObjectRef) -> &mut Self {
        let mut points = Vec::new();
        object.update_matrix_world(true);
        object.traverse(&mut |node| {
            let node = node.borrow();
            let Some(position) = node
                .geometry()
                .and_then(|geometry| cpu_attribute(geometry, "position"))
            else {
                return;
            };
            points.extend((0..position.count()).map(|i| {
                let mut point = position.get_vector3(i);
                point.apply_matrix4(&node.matrix_world);
                point
            }));
        });
        self.set_from_points(&points)
    }

    /// `ConvexHull.containsPoint( point )`. An empty hull contains every
    /// point, as in three.js.
    pub fn contains_point(&self, point: &Vector3) -> bool {
        !self
            .faces
            .iter()
            .any(|face| face.distance_to_point(point) > self.tolerance)
    }

    /// `ConvexHull.intersectRay( ray, target )`.
    ///
    /// Based on "Fast Ray-Convex Polyhedron Intersection" by Eric Haines,
    /// GRAPHICS GEMS II.
    pub fn intersect_ray(&self, ray: &Ray) -> Option<Vector3> {
        let mut t_near = f64::NEG_INFINITY;
        let mut t_far = f64::INFINITY;

        for face in &self.faces {
            let v_n = face.distance_to_point(&ray.origin);
            let v_d = face.normal.dot(&ray.direction);

            // the origin sees the plane and the ray turns away from it
            if v_n > 0.0 && v_d >= 0.0 {
                return None;
            }

            let t = if v_d != 0.0 { -v_n / v_d } else { 0.0 };
            // the plane is behind the origin
            if t <= 0.0 {
                continue;
            }

            if v_d > 0.0 {
                t_far = t_far.min(t);
            } else {
                t_near = t_near.max(t);
            }
            if t_near > t_far {
                return None;
            }
        }

        // tNear first, since it is the closer intersection point
        Some(ray.at(if t_near != f64::NEG_INFINITY {
            t_near
        } else {
            t_far
        }))
    }

    /// `ConvexHull.intersectsRay( ray )`.
    pub fn intersects_ray(&self, ray: &Ray) -> bool {
        self.intersect_ray(ray).is_some()
    }

    /// `ConvexHull.makeEmpty()`.
    pub fn make_empty(&mut self) -> &mut Self {
        self.faces.clear();
        self.vertices.clear();
        self
    }
}
