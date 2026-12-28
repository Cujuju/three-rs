//! `PassNode::set_context_gi( ao, gi )`, rendered: the light reaches a lit
//! material once, whatever the occlusion, and the ambient light is occluded.
//! `tests/nodes_gi_context.rs` checks the shader against three's.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::nodes::tsl::{float, vec3};
use three_rs::{
    pass, AmbientLight, Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, RenderPipeline,
    Renderer, RendererParameters, Scene, ToneMapping,
};

const SIZE: u32 = 16;
/// Rounding of an 8 bit channel, and the half float target before it.
const TOLERANCE: f64 = 2.0;

fn srgb8(linear: f64) -> f64 {
    let encoded = if linear <= 0.0031308 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    encoded * 255.0
}

#[test]
fn gi_is_added_once_and_the_ambient_is_occluded() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.tone_mapping = ToneMapping::None;

    let scene = Scene::new();
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.0));
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(10.0, 10.0, 1, 1)),
        MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff)),
    ));
    let camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 5.0;
    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    const GI: f64 = 0.6;
    // The last is `set_context_ao()` in place of the GI: no GI is left.
    for (ao, gi) in [(1.0, GI), (0.5, GI), (0.5, 0.0)] {
        let scene_pass = pass(scene.clone(), camera.clone());
        scene_pass.set_context_gi(float(ao), vec3(GI, GI, GI));
        if gi == 0.0 {
            scene_pass.set_context_ao(float(ao));
        }
        let mut pipeline = RenderPipeline::new();
        pipeline.output_node = Some(scene_pass.texture_node("output"));
        pipeline.render(&mut renderer);
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        let centre = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
        let got = pixels[centre] as f64;
        // ( ambient + gi / ao ) * white / PI * ao
        let want = srgb8((ao + gi) / PI);
        assert!(
            (got - want).abs() <= TOLERANCE,
            "ao {ao}, gi {gi}: {got}, expected {want:.1}"
        );
    }
}
