//! Port of `three.js/examples/jsm/math/Octree.js`.

use std::rc::Rc;

use super::Capsule;
use crate::addons::geometry_access::{corner_vertices, cpu_attribute};
use crate::core::{Layers, ObjectRef};
use crate::math::math_utils::{js_max, js_min};
use crate::math::{Box3, Line3, Ray, Sphere, Triangle, Vector3};

/// Below this the two segments of a capsule test count as parallel.
const PARALLEL_EPSILON: f64 = 1e-10;

/// How far `calcBox()` grows the box at its minimum, "to account for regular
/// grid".
const GRID_OFFSET: f64 = 0.01;

/// The push that moves a shape out of an [`Octree`]'s triangles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OctreeCollision {
    /// Unit direction of the push.
    pub normal: Vector3,
    /// Length of the push.
    pub depth: f64,
}

/// The collision of a shape with one triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleCollision {
    /// Unit direction away from the triangle.
    pub normal: Vector3,
    /// The contact point.
    pub point: Vector3,
    /// How deep the shape is in the triangle.
    pub depth: f64,
}

/// The result of [`Octree::ray_intersect`].
#[derive(Clone, Debug)]
pub struct OctreeRayIntersection {
    /// Distance from the ray's origin.
    pub distance: f64,
    /// The triangle hit.
    pub triangle: Rc<Triangle>,
    /// The point hit.
    pub position: Vector3,
}

/// `Octree` — triangles in a spatial tree, for collision detection.
///
/// A triangle that crosses several cells is in each of them. The cells share
/// it through its `Rc`, which is the identity the queries deduplicate by.
#[derive(Clone, Debug)]
pub struct Octree {
    /// `Octree.box` — the box that is split. `None` until
    /// [`calc_box`](Self::calc_box).
    pub box3: Option<Box3>,
    /// `Octree.bounds` — the bounds of the triangles added.
    pub bounds: Box3,
    /// `Octree.layers` — which meshes
    /// [`from_graph_node`](Self::from_graph_node) reads.
    pub layers: Layers,
    /// `Octree.trianglesPerLeaf` — a cell with more is split. Applies to this
    /// tree's direct cells: deeper ones use the default, as in three.js.
    pub triangles_per_leaf: usize,
    /// `Octree.maxLevel` — the deepest level. Applies as
    /// [`triangles_per_leaf`](Self::triangles_per_leaf) does.
    pub max_level: usize,
    sub_trees: Vec<Octree>,
    triangles: Vec<Rc<Triangle>>,
}

impl Default for Octree {
    fn default() -> Self {
        Self::new(None)
    }
}

/// `lineToLineClosestPoints()` — the closest points of two segments.
fn line_to_line_closest_points(line1: &Line3, line2: &Line3) -> (Vector3, Vector3) {
    let mut r = line1.delta();
    let mut s = line2.delta();
    let mut w = line2.start;
    w.sub(&line1.start);

    let a = r.dot(&s);
    let b = r.dot(&r);
    let c = s.dot(&s);
    let d = s.dot(&w);
    let e = r.dot(&w);

    let divisor = b * c - a * a;
    let (t1, t2) = if divisor.abs() < PARALLEL_EPSILON {
        let d1 = -d / c;
        let d2 = (a - d) / c;
        if (d1 - 0.5).abs() < (d2 - 0.5).abs() {
            (0.0, d1)
        } else {
            (1.0, d2)
        }
    } else {
        let t1 = (d * a + e * c) / divisor;
        (t1, (t1 * a - d) / c)
    };
    let t2 = js_max(0.0, js_min(1.0, t2));
    let t1 = js_max(0.0, js_min(1.0, t1));

    r.multiply_scalar(t1).add(&line1.start);
    s.multiply_scalar(t2).add(&line2.start);
    (r, s)
}

/// The three edges of a triangle.
fn edges(triangle: &Triangle) -> [Line3; 3] {
    [
        Line3::new(triangle.a, triangle.b),
        Line3::new(triangle.b, triangle.c),
        Line3::new(triangle.c, triangle.a),
    ]
}

/// The push from `from` to `to`.
fn collision(from: &Vector3, to: &Vector3) -> OctreeCollision {
    let mut normal = *to;
    normal.sub(from);
    let depth = normal.length();
    normal.normalize();
    OctreeCollision { normal, depth }
}

impl TriangleCollision {
    /// The translation that resolves the collision.
    fn push(&self) -> Vector3 {
        let mut push = self.normal;
        push.multiply_scalar(self.depth);
        push
    }
}

impl Octree {
    /// `new Octree( box )`.
    pub fn new(box3: impl Into<Option<Box3>>) -> Self {
        Self {
            box3: box3.into(),
            bounds: Box3::default(),
            layers: Layers::default(),
            triangles_per_leaf: 8,
            max_level: 16,
            sub_trees: Vec::new(),
            triangles: Vec::new(),
        }
    }

    /// `Octree.subTrees`.
    pub fn sub_trees(&self) -> &[Octree] {
        &self.sub_trees
    }

    /// `Octree.triangles` — the triangles of a leaf, or the ones added since
    /// the last [`split`](Self::split).
    pub fn triangles(&self) -> &[Rc<Triangle>] {
        &self.triangles
    }

    /// `Octree.addTriangle( triangle )`. Call [`build`](Self::build) once all
    /// are added.
    pub fn add_triangle(&mut self, triangle: Triangle) -> &mut Self {
        for point in [&triangle.a, &triangle.b, &triangle.c] {
            self.bounds.expand_by_point(point);
        }
        self.triangles.push(Rc::new(triangle));
        self
    }

    /// `Octree.calcBox()`.
    pub fn calc_box(&mut self) -> &mut Self {
        let mut box3 = self.bounds;
        // offset small amount to account for regular grid
        box3.min.sub_scalar(GRID_OFFSET);
        self.box3 = Some(box3);
        self
    }

    /// `Octree.split( level )`.
    pub fn split(&mut self, level: usize) -> &mut Self {
        let Some(box3) = self.box3 else {
            return self;
        };

        let mut half_size = box3.max;
        half_size.sub(&box3.min).multiply_scalar(0.5);

        let mut sub_trees = Vec::with_capacity(8);
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    let mut offset = Vector3::new(x as f64, y as f64, z as f64);
                    let mut min = box3.min;
                    min.add(offset.multiply(&half_size));
                    let mut max = min;
                    max.add(&half_size);
                    sub_trees.push(Octree::new(Box3::new(min, max)));
                }
            }
        }

        while let Some(triangle) = self.triangles.pop() {
            for sub_tree in &mut sub_trees {
                if sub_tree
                    .box3
                    .is_some_and(|box3| box3.intersects_triangle(&triangle))
                {
                    sub_tree.triangles.push(Rc::clone(&triangle));
                }
            }
        }

        for mut sub_tree in sub_trees {
            let len = sub_tree.triangles.len();
            if len > self.triangles_per_leaf && level < self.max_level {
                sub_tree.split(level + 1);
            }
            if len != 0 {
                self.sub_trees.push(sub_tree);
            }
        }
        self
    }

    /// `Octree.build()`.
    pub fn build(&mut self) -> &mut Self {
        self.calc_box();
        self.split(0)
    }

    /// The shared body of `getRayTriangles()` and its siblings: the triangles
    /// of every leaf whose box passes `intersects`, each once.
    fn collect_triangles(
        &self,
        intersects: &dyn Fn(&Box3) -> bool,
        triangles: &mut Vec<Rc<Triangle>>,
    ) {
        for sub_tree in &self.sub_trees {
            if !sub_tree.box3.as_ref().is_some_and(intersects) {
                continue;
            }
            if sub_tree.triangles.is_empty() {
                sub_tree.collect_triangles(intersects, triangles);
                continue;
            }
            for triangle in &sub_tree.triangles {
                if !triangles.iter().any(|seen| Rc::ptr_eq(seen, triangle)) {
                    triangles.push(Rc::clone(triangle));
                }
            }
        }
    }

    /// `Octree.getRayTriangles( ray, triangles )` — the triangles that `ray`
    /// may hit.
    pub fn get_ray_triangles(&self, ray: &Ray) -> Vec<Rc<Triangle>> {
        let mut triangles = Vec::new();
        self.collect_triangles(&|box3| ray.intersects_box(box3), &mut triangles);
        triangles
    }

    /// `Octree.getSphereTriangles( sphere, triangles )`.
    pub fn get_sphere_triangles(&self, sphere: &Sphere) -> Vec<Rc<Triangle>> {
        let mut triangles = Vec::new();
        self.collect_triangles(&|box3| sphere.intersects_box(box3), &mut triangles);
        triangles
    }

    /// `Octree.getBoxTriangles( box, triangles )`.
    pub fn get_box_triangles(&self, box_: &Box3) -> Vec<Rc<Triangle>> {
        let mut triangles = Vec::new();
        self.collect_triangles(&|box3| box_.intersects_box(box3), &mut triangles);
        triangles
    }

    /// `Octree.getCapsuleTriangles( capsule, triangles )`.
    pub fn get_capsule_triangles(&self, capsule: &Capsule) -> Vec<Rc<Triangle>> {
        let mut triangles = Vec::new();
        self.collect_triangles(&|box3| capsule.intersects_box(box3), &mut triangles);
        triangles
    }

    /// `Octree.triangleCapsuleIntersect( capsule, triangle )`.
    pub fn triangle_capsule_intersect(
        &self,
        capsule: &Capsule,
        triangle: &Triangle,
    ) -> Option<TriangleCollision> {
        let plane = triangle.get_plane();
        let d1 = plane.distance_to_point(&capsule.start) - capsule.radius;
        let d2 = plane.distance_to_point(&capsule.end) - capsule.radius;

        if (d1 > 0.0 && d2 > 0.0) || (d1 < -capsule.radius && d2 < -capsule.radius) {
            return None;
        }

        let delta = (d1 / (d1.abs() + d2.abs())).abs();
        let mut intersect_point = capsule.start;
        intersect_point.lerp(&capsule.end, delta);

        if triangle.contains_point(&intersect_point) {
            return Some(TriangleCollision {
                normal: plane.normal,
                point: intersect_point,
                depth: js_min(d1, d2).abs(),
            });
        }

        let r2 = capsule.radius * capsule.radius;
        let line1 = Line3::new(capsule.start, capsule.end);
        for line2 in edges(triangle) {
            let (point1, point2) = line_to_line_closest_points(&line1, &line2);
            if point1.distance_to_squared(&point2) < r2 {
                let mut normal = point1;
                normal.sub(&point2).normalize();
                return Some(TriangleCollision {
                    normal,
                    point: point2,
                    depth: capsule.radius - point1.distance_to(&point2),
                });
            }
        }
        None
    }

    /// `Octree.triangleBoxIntersect( box, triangle )`.
    pub fn triangle_box_intersect(
        &self,
        box_: &Box3,
        triangle: &Triangle,
    ) -> Option<TriangleCollision> {
        // cheap check
        let mut bounds = Box3::default();
        bounds.set_from_points(&[triangle.a, triangle.b, triangle.c]);
        if !bounds.intersects_box(box_) {
            return None;
        }

        // expensive check
        if !box_.intersects_triangle(triangle) {
            return None;
        }

        // which corner of the box is "deepest" into the plane
        let plane = triangle.get_plane();
        let mut point = Vector3::default();
        for axis in 0..3 {
            let corner = if plane.normal.get_component(axis) > 0.0 {
                &box_.min
            } else {
                &box_.max
            };
            point.set_component(axis, corner.get_component(axis));
        }

        // negative because of the intersection
        let distance = plane.distance_to_point(&point);
        // project the point onto the triangle surface
        point.add_scaled_vector(&plane.normal, distance);
        Some(TriangleCollision {
            normal: plane.normal,
            point,
            depth: -distance,
        })
    }

    /// `Octree.triangleSphereIntersect( sphere, triangle )`.
    pub fn triangle_sphere_intersect(
        &self,
        sphere: &Sphere,
        triangle: &Triangle,
    ) -> Option<TriangleCollision> {
        let plane = triangle.get_plane();
        if !sphere.intersects_plane(&plane) {
            return None;
        }

        let depth = plane.distance_to_sphere(sphere).abs();
        let r2 = sphere.radius * sphere.radius - depth * depth;
        let plain_point = plane.project_point(&sphere.center);

        if triangle.contains_point(&sphere.center) {
            return Some(TriangleCollision {
                normal: plane.normal,
                point: plain_point,
                depth,
            });
        }

        for line in edges(triangle) {
            let point = line.closest_point_to_point(&plain_point, true);
            let d = point.distance_to_squared(&sphere.center);
            if d < r2 {
                let mut normal = sphere.center;
                normal.sub(&point).normalize();
                return Some(TriangleCollision {
                    normal,
                    point,
                    depth: sphere.radius - d.sqrt(),
                });
            }
        }
        None
    }

    /// `Octree.boxIntersect( box )`.
    pub fn box_intersect(&self, box_: &Box3) -> Option<OctreeCollision> {
        let mut moved = *box_;
        let mut hit = false;
        for triangle in self.get_box_triangles(box_) {
            if let Some(result) = self.triangle_box_intersect(&moved, &triangle) {
                hit = true;
                moved.translate(&result.push());
            }
        }
        hit.then(|| collision(&box_.get_center(), &moved.get_center()))
    }

    /// `Octree.sphereIntersect( sphere )`.
    pub fn sphere_intersect(&self, sphere: &Sphere) -> Option<OctreeCollision> {
        let mut moved = *sphere;
        let mut hit = false;
        for triangle in self.get_sphere_triangles(sphere) {
            if let Some(result) = self.triangle_sphere_intersect(&moved, &triangle) {
                hit = true;
                moved.center.add(&result.push());
            }
        }
        hit.then(|| collision(&sphere.center, &moved.center))
    }

    /// `Octree.capsuleIntersect( capsule )`.
    pub fn capsule_intersect(&self, capsule: &Capsule) -> Option<OctreeCollision> {
        let mut moved = *capsule;
        let mut hit = false;
        for triangle in self.get_capsule_triangles(capsule) {
            if let Some(result) = self.triangle_capsule_intersect(&moved, &triangle) {
                hit = true;
                moved.translate(&result.push());
            }
        }
        hit.then(|| collision(&capsule.get_center(), &moved.get_center()))
    }

    /// `Octree.rayIntersect( ray )` — the closest front face hit.
    pub fn ray_intersect(&self, ray: &Ray) -> Option<OctreeRayIntersection> {
        let mut closest: Option<OctreeRayIntersection> = None;
        for triangle in self.get_ray_triangles(ray) {
            let Some(point) = ray.intersect_triangle(&triangle.a, &triangle.b, &triangle.c, true)
            else {
                continue;
            };
            let mut offset = point;
            let distance = offset.sub(&ray.origin).length();
            if closest.as_ref().is_none_or(|hit| hit.distance > distance) {
                closest = Some(OctreeRayIntersection {
                    distance,
                    triangle,
                    position: *offset.add(&ray.origin),
                });
            }
        }
        closest
    }

    /// `Octree.fromGraphNode( group )` — adds the triangles of every mesh
    /// under `group` that shares a layer with [`layers`](Self::layers), in
    /// world space, and [`build`](Self::build)s the tree.
    ///
    /// Meshes with unreadable positions or invalid indices are skipped.
    #[allow(clippy::wrong_self_convention)] // three.js's name; it writes `self` in place.
    pub fn from_graph_node(&mut self, group: &ObjectRef) -> &mut Self {
        group.update_world_matrix(true, true);

        group.traverse(&mut |node| {
            let node = node.borrow();
            if !node.is_mesh() || !self.layers.test(&node.layers) {
                return;
            }
            let Some(geometry) = node.geometry() else {
                return;
            };
            let (Some(position), Some(corners)) = (
                cpu_attribute(geometry, "position"),
                corner_vertices(geometry),
            ) else {
                return;
            };

            for corners in corners.as_chunks::<3>().0 {
                let [a, b, c] = corners.map(|i| {
                    let mut vertex = position.get_vector3(i);
                    vertex.apply_matrix4(&node.matrix_world);
                    vertex
                });
                self.add_triangle(Triangle::new(a, b, c));
            }
        });

        self.build()
    }

    /// `Octree.clear()`.
    pub fn clear(&mut self) -> &mut Self {
        self.box3 = None;
        self.bounds.make_empty();
        self.sub_trees.clear();
        self.triangles.clear();
        self
    }
}
