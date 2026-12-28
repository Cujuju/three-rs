//! When a named uniform group's block is written: `NodeManager.updateGroup()`.
//! `tests/nodes_tsl_batch.rs` checks the shader against three's.
//!
//! Builds a `Renderer`, so it needs a GPU adapter.

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::nodes::tsl::{
    float, frame_group, instance_index, instanced_array, uniform_group, uniform_settable, vec4_join,
};
use three_rs::nodes::{ComputeFlow, NodeUpdateType, Type};
use three_rs::{
    Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters, Scene,
    ToneMapping,
};

const SIZE: u32 = 8;

/// Red comes from a group nothing updates, green from `frame_group()` and
/// blue from the object group. All three values change every frame.
#[test]
fn a_group_is_written_when_its_update_type_says_so() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.tone_mapping = ToneMapping::None;

    let manual = uniform_group("manual", 0, NodeUpdateType::None);
    let (red, set_red) = uniform_settable(Type::F32, vec![0.0]);
    let (green, set_green) = uniform_settable(Type::F32, vec![0.0]);
    let (blue, set_blue) = uniform_settable(Type::F32, vec![0.0]);
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(vec![
        red.set_group(manual),
        green.set_group(frame_group()),
        blue,
        float(1.0),
    ]));
    let scene = Scene::new();
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(10.0, 10.0, 1, 1)),
        material,
    ));
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 2.0;

    let mut frame = |value: f64| {
        for cell in [&set_red, &set_green, &set_blue] {
            cell.set(vec![value]);
        }
        renderer.render(&scene, &mut camera);
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        let centre = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
        [0, 1, 2].map(|channel| pixels[centre + channel])
    };
    const ON: u8 = 255;
    assert_eq!(frame(0.0), [0, 0, 0]);
    assert_eq!(frame(1.0), [0, ON, ON]);
    manual.needs_update();
    assert_eq!(frame(1.0), [ON, ON, ON]);
    assert_eq!(frame(0.0), [ON, 0, 0]);
}

/// `compute()` has a render id of its own, so a `Render` group is written for
/// each dispatch.
#[test]
fn a_render_group_is_written_for_each_dispatch() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    let (value, set_value) = uniform_settable(Type::F32, vec![0.0]);
    let value = value.set_group(uniform_group("per_render", 0, NodeUpdateType::Render));
    let out = instanced_array(1, Type::F32);
    let flow = ComputeFlow::new(vec![out.element(instance_index()).assign(value)], 1);
    for wanted in [1.0, 2.0] {
        set_value.set(vec![wanted]);
        renderer.compute(&flow).unwrap();
        let got = renderer.read_storage_buffer(&out).unwrap();
        assert_eq!(got[0] as f64, wanted);
    }
}

/// A clipping plane reuses the manual block's slot while clipping is enabled.
/// Returning to the first program must restore its bytes even at version zero.
#[test]
fn clipping_cannot_leave_a_manual_group_with_stale_contents() {
    use three_rs::math::{Plane, Vector3};
    use three_rs::nodes::tsl::{position_local, vec3, OverrideNodes};
    use three_rs::ClippingGroup;

    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.tone_mapping = ToneMapping::None;

    let manual = uniform_group("manual", 0, NodeUpdateType::None);
    let (red, set_red) = uniform_settable(Type::F32, vec![1.0]);
    let mut material = MeshBasicNodeMaterial::new();
    // Clip-space positions keep the render group absent until clipping starts.
    material.vertex_node = Some(vec4_join(vec![position_local(), float(1.0)]));
    // A fixed view position leaves the clipping plane at group 0, binding 0.
    let mut overrides = OverrideNodes::default();
    overrides.position_view = Some(vec3(0.0, 0.0, 0.0));
    material.context_overrides = Some(overrides);
    material.fragment_node = Some(vec4_join(vec![
        red.set_group(manual),
        float(0.0),
        float(0.0),
        float(1.0),
    ]));
    let scene = Scene::new();
    let clip = ClippingGroup::of(ClippingGroup {
        clipping_planes: vec![Plane::new(Vector3::new(0.0, 1.0, 0.0), 2.0)],
        ..ClippingGroup::default()
    });
    scene.add(&clip);
    clip.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 2.0;

    let mut draw = |enabled| {
        clip.borrow_mut()
            .payload
            .clipping_group_mut()
            .unwrap()
            .enabled = enabled;
        renderer.render(&scene, &mut camera);
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        pixels[((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize]
    };
    assert_eq!(draw(false), 255);
    assert_eq!(draw(true), 255);
    assert_eq!(draw(false), 255, "the plane overwrote the red channel");
    set_red.set(vec![0.0]);
    assert_eq!(
        draw(false),
        255,
        "a valid manual stamp must suppress uploads"
    );
    manual.needs_update();
    assert_eq!(draw(false), 0);
}
