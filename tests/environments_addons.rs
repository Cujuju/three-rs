//! Tests for `ColorEnvironment` and `DebugEnvironment`.

use three_rs::materials::{MaterialKind, Side};
use three_rs::math::Color;
use three_rs::{ColorEnvironment, DebugEnvironment};

#[test]
fn color_environment_builds_back_sided_sphere_scene() {
    let scene = ColorEnvironment::new(Color::new(0.2, 0.4, 0.8));
    assert_eq!(scene.node.borrow().name, "ColorEnvironment");
    let children = scene.children();
    assert_eq!(children.len(), 1);
    let obj = children[0].borrow();
    let mesh = obj.mesh().expect("sphere mesh");
    let mat = mesh.material.as_ref().expect("material");
    assert_eq!(mat.side, Side::Back);
    assert!((mat.color.r - 0.2).abs() < 1e-12);
    assert!((mat.color.g - 0.4).abs() < 1e-12);
    assert!((mat.color.b - 0.8).abs() < 1e-12);
}

#[test]
fn debug_environment_builds_room_light_and_three_panels() {
    let scene = DebugEnvironment::new();
    let children = scene.children();
    // 1 room + 1 point light + 3 emissive panels = 5 children.
    assert_eq!(children.len(), 5);
    assert_eq!(children[0].borrow().scale.x, 10.0);
    assert!(children[1].borrow().light().is_some());
    assert_eq!(children[1].borrow().light().unwrap().light.intensity, 50.0);
    for panel in &children[2..] {
        let obj = panel.borrow();
        let mat = obj.mesh().unwrap().material.as_ref().unwrap();
        assert_eq!(mat.kind, MaterialKind::Lambert);
        assert_eq!(mat.emissive_intensity, 10.0);
    }
}
