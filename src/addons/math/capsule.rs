//! Port of `three.js/examples/jsm/math/Capsule.js`.

use crate::math::{Box3, Vector3};

/// `Capsule` — a line segment with a radius, for collision detection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    /// `Capsule.start`.
    pub start: Vector3,
    /// `Capsule.end`.
    pub end: Vector3,
    /// `Capsule.radius`.
    pub radius: f64,
}

impl Default for Capsule {
    /// `new Capsule()`: the unit segment up the y axis, with radius 1.
    fn default() -> Self {
        Self::new(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            1.0,
        )
    }
}

impl Capsule {
    /// `new Capsule( start, end, radius )`.
    pub fn new(start: Vector3, end: Vector3, radius: f64) -> Self {
        Self { start, end, radius }
    }

    /// `Capsule.set( start, end, radius )`.
    pub fn set(&mut self, start: &Vector3, end: &Vector3, radius: f64) -> &mut Self {
        *self = Self::new(*start, *end, radius);
        self
    }

    /// `Capsule.copy( capsule )`.
    pub fn copy(&mut self, capsule: &Self) -> &mut Self {
        *self = *capsule;
        self
    }

    /// `Capsule.getCenter( target )`.
    pub fn get_center(&self) -> Vector3 {
        let mut center = self.end;
        center.add(&self.start).multiply_scalar(0.5);
        center
    }

    /// `Capsule.translate( v )`.
    pub fn translate(&mut self, v: &Vector3) -> &mut Self {
        self.start.add(v);
        self.end.add(v);
        self
    }

    /// `Capsule.intersectsBox( box )` — conservative: it tests the projections
    /// on the three axis planes, so a near miss can report `true`.
    pub fn intersects_box(&self, box_: &Box3) -> bool {
        // Each plane test is the conjunction of its two axes, so all three
        // together test every axis once.
        (0..3).all(|axis| self.overlaps_axis(box_, axis))
    }

    /// One axis of `checkAABBAxis()`.
    fn overlaps_axis(&self, box_: &Box3, axis: usize) -> bool {
        let (p1, p2) = (self.start.get_component(axis), self.end.get_component(axis));
        let (min, max) = (box_.min.get_component(axis), box_.max.get_component(axis));
        (min - p1 < self.radius || min - p2 < self.radius)
            && (p1 - max < self.radius || p2 - max < self.radius)
    }
}
