//! Port of `three.js/examples/jsm/math/OBB.js`.

use crate::math::math_utils::clamp;
use crate::math::{Box3, Matrix3, Matrix4, Plane, Ray, Sphere, Vector3};

/// `OBB` — an oriented bounding box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb {
    /// `OBB.center`.
    pub center: Vector3,
    /// `OBB.halfSize` — positive halfwidth extents along each axis.
    pub half_size: Vector3,
    /// `OBB.rotation`.
    pub rotation: Matrix3,
}

impl Default for Obb {
    /// `new OBB()`: a point at the origin, unrotated.
    fn default() -> Self {
        let zero = Vector3::new(0.0, 0.0, 0.0);
        Self::new(zero, zero, Matrix3::identity())
    }
}

impl Obb {
    /// `new OBB( center, halfSize, rotation )`.
    pub fn new(center: Vector3, half_size: Vector3, rotation: Matrix3) -> Self {
        Self {
            center,
            half_size,
            rotation,
        }
    }

    /// `OBB.set( center, halfSize, rotation )`.
    pub fn set(&mut self, center: &Vector3, half_size: &Vector3, rotation: &Matrix3) -> &mut Self {
        *self = Self::new(*center, *half_size, *rotation);
        self
    }

    /// `OBB.copy( obb )`.
    pub fn copy(&mut self, obb: &Self) -> &mut Self {
        *self = *obb;
        self
    }

    /// `OBB.getSize( target )`.
    pub fn get_size(&self) -> Vector3 {
        let mut size = self.half_size;
        size.multiply_scalar(2.0);
        size
    }

    /// The box's three axes: the columns of `rotation`.
    fn axes(&self) -> [Vector3; 3] {
        let mut x = Vector3::default();
        let mut y = Vector3::default();
        let mut z = Vector3::default();
        self.rotation.extract_basis(&mut x, &mut y, &mut z);
        [x, y, z]
    }

    /// `OBB.clampPoint( point, target )` — the point of the box closest to
    /// `point`.
    ///
    /// Reference: Closest Point on OBB to Point in Real-Time Collision
    /// Detection by Christer Ericson (chapter 5.1.4).
    pub fn clamp_point(&self, point: &Vector3) -> Vector3 {
        let mut offset = *point;
        offset.sub(&self.center);

        // start at the center and walk along each axis towards the point
        let mut target = self.center;
        for (i, mut axis) in self.axes().into_iter().enumerate() {
            let half = self.half_size.get_component(i);
            let distance = clamp(offset.dot(&axis), -half, half);
            target.add(axis.multiply_scalar(distance));
        }
        target
    }

    /// `OBB.containsPoint( point )`.
    pub fn contains_point(&self, point: &Vector3) -> bool {
        let mut offset = *point;
        offset.sub(&self.center);
        let axes = self.axes();
        (0..3).all(|i| offset.dot(&axes[i]).abs() <= self.half_size.get_component(i))
    }

    /// `OBB.intersectsBox3( box3 )`.
    pub fn intersects_box3(&self, box3: &Box3) -> bool {
        self.intersects_obb(Self::default().from_box3(box3), None)
    }

    /// `OBB.intersectsSphere( sphere )`.
    pub fn intersects_sphere(&self, sphere: &Sphere) -> bool {
        let closest_point = self.clamp_point(&sphere.center);
        closest_point.distance_to_squared(&sphere.center) <= sphere.radius * sphere.radius
    }

    /// `OBB.intersectsOBB( obb, epsilon )`. `epsilon` counteracts the
    /// arithmetic error of near-parallel edges; `None` is three.js's default,
    /// `Number.EPSILON`.
    ///
    /// Reference: OBB-OBB Intersection in Real-Time Collision Detection by
    /// Christer Ericson (chapter 4.4.1), whose names the code uses.
    pub fn intersects_obb(&self, obb: &Self, epsilon: Option<f64>) -> bool {
        let epsilon = epsilon.unwrap_or(f64::EPSILON);
        let (a_u, b_u) = (self.axes(), obb.axes());
        let (a_e, b_e) = (self.half_size.to_array(), obb.half_size.to_array());

        // rotation matrix expressing b in a's coordinate frame
        let r: [[f64; 3]; 3] =
            std::array::from_fn(|i| std::array::from_fn(|j| a_u[i].dot(&b_u[j])));
        let abs_r: [[f64; 3]; 3] =
            std::array::from_fn(|i| std::array::from_fn(|j| r[i][j].abs() + epsilon));

        // translation vector, in a's coordinate frame
        let mut offset = obb.center;
        offset.sub(&self.center);
        let t: [f64; 3] = std::array::from_fn(|i| offset.dot(&a_u[i]));

        // test axes L = A0, L = A1, L = A2
        for i in 0..3 {
            let ra = a_e[i];
            let rb = b_e[0] * abs_r[i][0] + b_e[1] * abs_r[i][1] + b_e[2] * abs_r[i][2];
            if t[i].abs() > ra + rb {
                return false;
            }
        }

        // test axes L = B0, L = B1, L = B2
        for i in 0..3 {
            let ra = a_e[0] * abs_r[0][i] + a_e[1] * abs_r[1][i] + a_e[2] * abs_r[2][i];
            let rb = b_e[i];
            if (t[0] * r[0][i] + t[1] * r[1][i] + t[2] * r[2][i]).abs() > ra + rb {
                return false;
            }
        }

        // test axes L = Ai x Bj. `lo` / `hi` are the two axes other than the
        // crossed one, in ascending order.
        const OTHERS: [(usize, usize); 3] = [(1, 2), (0, 2), (0, 1)];
        for i in 0..3 {
            let (a_lo, a_hi) = OTHERS[i];
            let (next, after) = ((i + 1) % 3, (i + 2) % 3);
            for j in 0..3 {
                let (b_lo, b_hi) = OTHERS[j];
                let ra = a_e[a_lo] * abs_r[a_hi][j] + a_e[a_hi] * abs_r[a_lo][j];
                let rb = b_e[b_lo] * abs_r[i][b_hi] + b_e[b_hi] * abs_r[i][b_lo];
                if (t[after] * r[next][j] - t[next] * r[after][j]).abs() > ra + rb {
                    return false;
                }
            }
        }

        // since no separating axis is found, the OBBs must be intersecting
        true
    }

    /// `OBB.intersectsPlane( plane )`.
    ///
    /// Reference: Testing Box Against Plane in Real-Time Collision Detection
    /// by Christer Ericson (chapter 5.2.3). Like three.js this reads the plane
    /// as `normal · p = constant`, the reference's convention, whereas
    /// [`Plane`] elsewhere is `normal · p + constant = 0`.
    pub fn intersects_plane(&self, plane: &Plane) -> bool {
        let [x, y, z] = self.axes();
        // projection interval radius of this OBB onto the plane normal
        let r = self.half_size.x * plane.normal.dot(&x).abs()
            + self.half_size.y * plane.normal.dot(&y).abs()
            + self.half_size.z * plane.normal.dot(&z).abs();
        let d = plane.normal.dot(&self.center) - plane.constant;
        d.abs() <= r
    }

    /// `OBB.intersectRay( ray, target )` — the intersection point closest to
    /// the ray's origin, or `None` when the ray misses.
    pub fn intersect_ray(&self, ray: &Ray) -> Option<Vector3> {
        let mut aabb = Box3::default();
        aabb.set_from_center_and_size(&Vector3::new(0.0, 0.0, 0.0), &self.get_size());

        let mut matrix = Matrix4::identity();
        matrix.set_from_matrix3(&self.rotation).set_position(
            self.center.x,
            self.center.y,
            self.center.z,
        );
        let mut inverse = matrix;
        inverse.invert();

        // the test runs in the local space of the OBB
        let mut local_ray = *ray;
        local_ray.apply_matrix4(&inverse);
        let mut point = local_ray.intersect_box(&aabb)?;
        point.apply_matrix4(&matrix);
        Some(point)
    }

    /// `OBB.intersectsRay( ray )`.
    pub fn intersects_ray(&self, ray: &Ray) -> bool {
        self.intersect_ray(ray).is_some()
    }

    /// `OBB.fromBox3( box3 )`.
    #[allow(clippy::wrong_self_convention)] // three.js's name; it writes `self` in place.
    pub fn from_box3(&mut self, box3: &Box3) -> &mut Self {
        self.center = box3.get_center();
        self.half_size = box3.get_size();
        self.half_size.multiply_scalar(0.5);
        self.rotation = Matrix3::identity();
        self
    }

    /// `OBB.equals( obb )`.
    pub fn equals(&self, obb: &Self) -> bool {
        obb.center.equals(&self.center)
            && obb.half_size.equals(&self.half_size)
            && obb.rotation.equals(&self.rotation)
    }

    /// `OBB.applyMatrix4( matrix )`. Like three.js the translation is added to
    /// `center` as it is; the centre is not rotated or scaled.
    pub fn apply_matrix4(&mut self, matrix: &Matrix4) -> &mut Self {
        let e = &matrix.elements;
        let mut sx = Vector3::new(e[0], e[1], e[2]).length();
        let sy = Vector3::new(e[4], e[5], e[6]).length();
        let sz = Vector3::new(e[8], e[9], e[10]).length();
        if matrix.determinant() < 0.0 {
            sx = -sx;
        }

        let mut rotation = Matrix3::identity();
        rotation.set_from_matrix4(matrix);
        let inverse_scale = [1.0 / sx, 1.0 / sy, 1.0 / sz];
        for (i, element) in rotation.elements.iter_mut().enumerate() {
            *element *= inverse_scale[i / 3];
        }
        self.rotation.multiply(&rotation);

        self.half_size.multiply(&Vector3::new(sx, sy, sz));

        let mut translation = Vector3::default();
        translation.set_from_matrix_position(matrix);
        self.center.add(&translation);
        self
    }
}
