//! What `VertexNormalsHelper` and `VertexTangentsHelper` refuse. What they draw
//! is compared with three.js in `helpers_core.rs`.

use std::rc::Rc;

use three_rs::addons::helpers::{VertexNormalsHelper, VertexTangentsHelper};
use three_rs::core::BufferGeometry;
use three_rs::math::Color;
use three_rs::objects::Mesh;

#[test]
fn a_geometry_without_the_attribute_is_an_error() {
    let mesh = Mesh::new(Rc::new(BufferGeometry::new()), None);
    let red = Color::from_hex(0xff0000);
    assert!(VertexNormalsHelper::new(&mesh, 1.0, red).is_err());
    assert!(VertexTangentsHelper::new(&mesh, 1.0, red).is_err());
}
