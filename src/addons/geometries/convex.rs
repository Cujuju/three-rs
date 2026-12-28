//! Port of `three.js/examples/jsm/geometries/ConvexGeometry.js`.

use crate::addons::geometry_access::push_vector3;
use crate::addons::math::ConvexHull;
use crate::core::{BufferAttribute, BufferGeometry};
use crate::math::Vector3;

/// `new ConvexGeometry( points )` — the [`ConvexHull`] of `points` as a
/// flat-shaded, non-indexed geometry. Empty when the points span no hull.
pub fn convex_geometry(points: &[Vector3]) -> BufferGeometry {
    let mut hull = ConvexHull::new();
    hull.set_from_points(points);

    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    for face in hull.faces() {
        for vertex in face.vertices() {
            push_vector3(&mut vertices, &hull.vertices()[vertex]);
            push_vector3(&mut normals, &face.normal);
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    geometry
}
