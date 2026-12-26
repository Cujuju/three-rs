//! `passNode.getPreviousTextureNode( 'depth' )` — the depth attachment of the
//! frame before this one — and `getViewZNode()` over an orthographic camera.
//!
//! `PassNode.toggleTexture( 'depth' )` alternates `renderTarget.depthTexture`
//! with a clone before every render, so the first frame reads a texture
//! nothing has drawn into, which WebGPU initialises to zero, and each later
//! one reads what the frame before it left.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::nodes::tsl::{float, vec4_join};
use three_rs::nodes::NodeRef;
use three_rs::renderer::{RenderTarget, RenderTargetOptions, DEPTH_ATTACHMENT};
use three_rs::textures::TextureType;
use three_rs::{
    plane_geometry, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera, PassNode, QuadMesh,
    Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 8;
const NEAR: f64 = 1.0;
const FAR: f64 = 9.0;

fn renderer(antialias: bool, size: u32) -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.antialias = antialias;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(size as f64, size as f64);
    renderer
}

/// A pass over one plane that fills the view of an orthographic camera at the
/// origin, and the plane, to move along z between frames.
fn plane_pass() -> (PassNode, ObjectRef) {
    let camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, NEAR, FAR);
    let scene = Scene::new();
    let plane = Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    scene.add(&plane);
    let pass = PassNode::new();
    pass.set_scene(Rc::new(RefCell::new(scene)), Rc::new(RefCell::new(camera)));
    (pass, plane)
}

/// A quad writing `node`, and the target it is drawn into.
fn probe(node: NodeRef) -> (QuadMesh, RenderTarget) {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.depth_buffer = false;
    let target = RenderTarget::new_with_options(SIZE, SIZE, options)
        .expect("HalfFloatType is a colour type");
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(node);
    material.depth_test = false;
    material.depth_write = false;
    (QuadMesh::new(material), target)
}

/// One frame of `quad`, and its middle texel. The second quad goes to the
/// canvas: a render to the screen is what closes a frame in the port.
fn frame(renderer: &mut Renderer, (quad, target): &(QuadMesh, RenderTarget)) -> [f32; 4] {
    renderer.set_render_target(Some(target.clone()));
    renderer.render_quad(quad);
    renderer.set_render_target(None);
    renderer.render_quad(&QuadMesh::new(MeshBasicNodeMaterial::new()));
    let (_, _, pixels) = renderer
        .read_target_pixels_rgba16f(target)
        .expect("the probe is rgba16float");
    let i = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

/// The orthographic depth of a plane `distance` in front of the camera.
fn depth_at(distance: f64) -> f32 {
    ((distance - NEAR) / (FAR - NEAR)) as f32
}

fn assert_near(got: f32, expected: f32, what: &str) {
    assert!(
        (got - expected).abs() < 1e-3,
        "{what} is {got}, not {expected}"
    );
}

/// `( previous depth, depth, 0, 1 )` over four frames of a receding plane.
fn assert_previous_depth(antialias: bool) {
    let mut renderer = renderer(antialias, SIZE);
    let (pass, plane) = plane_pass();
    let probe = probe(vec4_join(vec![
        pass.previous_texture_node(DEPTH_ATTACHMENT).x(),
        pass.texture_node(DEPTH_ATTACHMENT).x(),
        float(0.0),
        float(1.0),
    ]));

    let mut before = 0.0;
    for distance in [2.0, 4.0, 7.0, 3.0] {
        plane.borrow_mut().position.z = -distance;
        let [previous, current, ..] = frame(&mut renderer, &probe);
        assert_near(current, depth_at(distance), "the frame's depth");
        assert_near(previous, before, "the previous frame's depth");
        before = depth_at(distance);
    }
    assert_eq!(pass.depth_texture().is_multisample(), antialias);

    // `setSize()` disposes both of the pair, so the previous one starts from
    // nothing again.
    renderer.set_size(2.0 * SIZE as f64, 2.0 * SIZE as f64);
    let [previous, current, ..] = frame(&mut renderer, &probe);
    assert_near(current, depth_at(3.0), "the resized frame's depth");
    assert_near(previous, 0.0, "the previous depth after a resize");
}

#[test]
fn the_previous_depth_is_last_frames() {
    assert_previous_depth(false);
}

/// Depth is never resolved, so both of the pair are multisampled.
#[test]
fn the_previous_depth_is_last_frames_under_msaa() {
    assert_previous_depth(true);
}

/// `depthToViewZ( …, camera )`: the pass's camera is orthographic, so its
/// view-space z is linear in the depth. The perspective conversion would give
/// `-viewZ = 1.8` here.
#[test]
fn view_z_of_an_orthographic_pass() {
    let mut renderer = renderer(false, SIZE);
    let (pass, plane) = plane_pass();
    plane.borrow_mut().position.z = -5.0;
    let probe = probe(vec4_join(vec![
        pass.view_z_node(DEPTH_ATTACHMENT).negate(),
        pass.linear_depth_node(DEPTH_ATTACHMENT),
        float(0.0),
        float(1.0),
    ]));
    let [z, linear, ..] = frame(&mut renderer, &probe);
    assert_near(z, 5.0, "-viewZ");
    assert_near(linear, 0.5, "the linear depth");
}
