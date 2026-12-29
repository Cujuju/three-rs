//! The viewport texture and depth nodes, and `uniformTexture()`, on the GPU.
//!
//! `viewportDepthTexture()` on a renderer with `stencil: true`: the canvas depth buffer is then `depth24plus-stencil8`, and the viewport
//! depth copy takes the same format (a texture-to-texture copy needs it). A
//! combined depth-stencil texture can only be bound as `texture_depth_2d`
//! through a view of its depth aspect alone; a view of both aspects fails
//! bind-group validation, so the frame below would not render.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::nodes::display::{
    viewport_depth_texture, viewport_linear_depth, viewport_mip_texture_level,
    viewport_opaque_mip_texture, viewport_opaque_mip_texture_level,
};
use three_rs::nodes::tsl::{
    block, depth, float, linear_depth_of, screen_uv, uniform_texture, vec2, vec3_join, vec4,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Wrapping;
use three_rs::{
    pass, plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PassNode, RenderTarget, Renderer, RendererParameters, Scene, Texture,
};

const W: u32 = 16;
const H: u32 = 16;

/// A 2x2 plane at `z` with `material`.
fn quad(material: MeshBasicNodeMaterial, z: f64) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.borrow_mut().position.z = z;
    mesh
}

/// An opaque red quad, then a transparent one in front of it whose colour
/// is the depth the red one left: every pixel is that grey, not red.
#[test]
fn viewport_depth_reads_a_depth_stencil_buffer() {
    let mut parameters = RendererParameters::default();
    parameters.stencil = true;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 10.0;
    camera.update_matrix_world();

    let scene = Scene::new();
    scene.add(&quad(
        MeshBasicNodeMaterial::line(Color::from_hex(0xff0000)),
        0.0,
    ));
    let mut depth = MeshBasicNodeMaterial::new();
    let d = viewport_depth_texture();
    depth.color_node = Some(vec3_join(vec![d.clone(), d.clone(), d]));
    depth.transparent = true;
    scene.add(&quad(depth, 1.0));

    renderer.render(&scene, &mut camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    assert_eq!((w, h), (W, H));
    let [r, g, b] = [pixels[0], pixels[1], pixels[2]];
    assert!(
        r == g && g == b && r > 0 && r < 255,
        "pixel 0 is {:?}",
        [r, g, b]
    );
}

const RED: u32 = 0xff0000;
const GREEN: u32 = 0x00ff00;

fn renderer(antialias: bool) -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.antialias = antialias;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer
}

/// An orthographic camera at `z = 10` with clip planes 0 and 20, so a quad at
/// `z` has the depth `( 10 - z ) / 20`.
fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 20.0);
    camera.node.borrow_mut().position.z = 10.0;
    camera.update_matrix_world();
    camera
}

/// The middle pixel of the canvas, in linear light.
fn middle(renderer: &mut Renderer) -> [f64; 3] {
    let (w, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    let at = ((H / 2 * w + W / 2) * 4) as usize;
    let [r, g, b] = [0, 1, 2].map(|i| u32::from(pixels[at + i]));
    let color = Color::from_hex(r << 16 | g << 8 | b);
    [color.r, color.g, color.b]
}

fn assert_near(got: [f64; 3], want: [f64; 3]) {
    let near = got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.01);
    assert!(near, "got {got:?}, want {want:?}");
}

fn grey(node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(node.to(Type::Vec3));
    material.transparent = true;
    material
}

/// Read back the actual attachment, independently of the effects' decoder.
#[test]
fn logarithmic_depth_follows_the_camera_and_material() {
    let mut parameters = RendererParameters::default();
    parameters.logarithmic_depth_buffer = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_size(W as f64, H as f64);
    let scene = Scene::new();
    let plane = quad(MeshBasicNodeMaterial::new(), 0.0);
    scene.add(&plane);
    scene.add(&quad(grey(viewport_depth_texture()), 1.0));

    // At distance 10, the geometric mean of 1 and 100, log depth is 0.5.
    let mut perspective = three_rs::PerspectiveCamera::new(45.0, 1.0, 1.0, 100.0);
    perspective.node.borrow_mut().position.z = 10.0;
    renderer.render(&scene, &mut perspective);
    assert_near(middle(&mut renderer), [0.5; 3]);

    let mut ortho = camera();
    ortho.far = 40.0;
    ortho.update_projection_matrix();
    renderer.render(&scene, &mut ortho);
    assert_near(middle(&mut renderer), [0.25; 3]);

    {
        let mut object = plane.borrow_mut();
        let material = object.mesh_mut().unwrap().material.as_mut().unwrap();
        material.depth_node = Some(float(0.75));
        material.set_needs_update();
    }
    renderer.render(&scene, &mut perspective);
    assert_near(middle(&mut renderer), [0.75; 3]);
}

/// The depth copy works in a multisampled pass, where the reading material
/// binds `texture_depth_multisampled_2d`. The one material is then drawn in a
/// single-sampled target and in the canvas again, so each pass has to get the
/// program for its own sample count.
#[test]
fn viewport_depth_reads_a_multisampled_buffer() {
    let mut renderer = renderer(true);
    let mut camera = camera();
    let scene = Scene::new();
    scene.add(&quad(
        MeshBasicNodeMaterial::line(Color::from_hex(RED)),
        0.0,
    ));
    scene.add(&quad(grey(viewport_depth_texture()), 1.0));
    let target = RenderTarget::new(W, H);

    for _ in 0..2 {
        renderer.render(&scene, &mut camera);
        assert_near(middle(&mut renderer), [0.5; 3]);

        renderer.set_render_target(Some(target.clone()));
        renderer.render(&scene, &mut camera);
        renderer.set_render_target(None);
        let pixels = renderer
            .read_render_target_pixels(&target, 0, 0, 1, 1, 0)
            .expect("readback");
        let got = f64::from(pixels[0]) / 255.0;
        assert!((got - 0.5).abs() < 0.01, "single-sampled depth is {got}");
    }
}

/// `linearDepth( value )` and `viewportLinearDepth` under an orthographic
/// camera are the buffer's own value, which is linear already.
#[test]
fn linear_depth_is_the_orthographic_buffer() {
    let mut renderer = renderer(false);
    let mut camera = camera();
    for node in [
        viewport_linear_depth(),
        linear_depth_of(viewport_depth_texture()),
    ] {
        let scene = Scene::new();
        scene.add(&quad(
            MeshBasicNodeMaterial::line(Color::from_hex(RED)),
            5.0,
        ));
        scene.add(&quad(grey(node), 6.0));
        renderer.render(&scene, &mut camera);
        assert_near(middle(&mut renderer), [0.25; 3]);
    }
}

/// `depth.assign()` puts a quad drawn in front behind one that is not.
#[test]
fn depth_assign_moves_the_fragment() {
    let mut renderer = renderer(false);
    let mut camera = camera();
    for (assigned, want) in [(0.9, [1.0, 0.0, 0.0]), (0.1, [0.0, 1.0, 0.0])] {
        let scene = Scene::new();
        scene.add(&quad(
            MeshBasicNodeMaterial::line(Color::from_hex(RED)),
            0.0,
        ));
        let mut material = MeshBasicNodeMaterial::new();
        material.fragment_node = Some(block(
            vec![depth().assign(assigned)],
            vec4(0.0, 1.0, 0.0, 1.0),
        ));
        scene.add(&quad(material, 5.0));
        renderer.render(&scene, &mut camera);
        assert_near(middle(&mut renderer), want);
    }
}

/// `viewportMipTexture()`'s last level is the average of the frame: half red,
/// half green. `viewportOpaqueMipTexture()` reads the same way.
#[test]
fn viewport_mips_average_the_frame() {
    let mut renderer = renderer(false);
    let mut camera = camera();
    let last_level = || float(f64::from(W.ilog2()));
    for node in [
        viewport_mip_texture_level(screen_uv(), last_level()),
        viewport_opaque_mip_texture_level(screen_uv(), last_level()),
    ] {
        let scene = Scene::new();
        let left = quad(MeshBasicNodeMaterial::line(Color::from_hex(RED)), 0.0);
        left.borrow_mut().position.x = -1.0;
        let right = quad(MeshBasicNodeMaterial::line(Color::from_hex(GREEN)), 0.0);
        right.borrow_mut().position.x = 1.0;
        scene.add(&left);
        scene.add(&right);
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(node.xyz());
        material.transparent = true;
        scene.add(&quad(material, 1.0));
        renderer.render(&scene, &mut camera);
        assert_near(middle(&mut renderer), [0.5, 0.5, 0.0]);
    }
}

/// Each depth node keeps the copy it made: the first node's second reader
/// still sees the depth from before the second node's copy.
#[test]
fn depth_nodes_do_not_share_a_copy() {
    let mut renderer = renderer(false);
    let mut camera = camera();
    let scene = Scene::new();
    let first = viewport_depth_texture();
    let mut readers = [
        grey(first.clone()),
        grey(viewport_depth_texture()),
        grey(first),
    ];
    for material in &mut readers {
        material.depth_write = true;
    }
    scene.add(&quad(
        MeshBasicNodeMaterial::line(Color::from_hex(RED)),
        0.0,
    ));
    for (i, material) in readers.into_iter().enumerate() {
        scene.add(&quad(material, 1.0 + i as f64));
    }
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [0.5; 3]);
}

/// `uniformTexture().value = other` changes the picture and builds nothing.
#[test]
fn uniform_texture_swaps_without_a_build() {
    let solid = |rgba: [u8; 4]| Texture::new(1, 1, Some(rgba.to_vec()));
    let mut renderer = renderer(false);
    let mut camera = camera();
    let node = uniform_texture(&solid([255, 0, 0, 255]));
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(node.node().xyz());
    let scene = Scene::new();
    scene.add(&quad(material, 0.0));
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [1.0, 0.0, 0.0]);

    assert!(renderer.info().build.programs_compiled > 0);
    node.set_value(&solid([0, 255, 0, 255]));
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [0.0, 1.0, 0.0]);
    assert_eq!(renderer.info().build.programs_compiled, 0);
}

/// A pass over one quad of `node`'s colour, on a background of `behind`.
fn nested_pass(behind: u32, node: NodeRef) -> PassNode {
    let scene = Scene::new();
    scene.add(&quad(
        MeshBasicNodeMaterial::line(Color::from_hex(behind)),
        0.0,
    ));
    scene.add(&quad(grey(node), 1.0));
    pass(
        Rc::new(RefCell::new(scene)),
        Rc::new(RefCell::new(camera())),
    )
}

/// A material reads the shared opaque copy and a pass whose own scene reads it
/// too. The outer read is still the outer frame, for that draw and for a later
/// one behind the same once-a-render guard.
#[test]
fn a_nested_render_keeps_the_outer_copy() {
    let mut renderer = renderer(false);
    let mut camera = camera();
    let nested = nested_pass(GREEN, viewport_opaque_mip_texture().xyz());
    let outer = || viewport_opaque_mip_texture().xyz();
    let half = |node: NodeRef| node.mul(0.5);

    let scene = Scene::new();
    scene.add(&quad(
        MeshBasicNodeMaterial::line(Color::from_hex(RED)),
        0.0,
    ));
    scene.add(&quad(
        grey(half(outer()).add(half(nested.texture_node("output").xyz()))),
        1.0,
    ));
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [0.5, 0.5, 0.0]);

    scene.add(&quad(grey(outer()), 2.0));
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [1.0, 0.0, 0.0]);
}

/// The texture a slot is swapped to may be a pass's, which has to render.
#[test]
fn uniform_texture_swaps_to_a_pass() {
    let mut renderer = renderer(false);
    let mut camera = camera();
    let green = nested_pass(RED, vec4(0.0, 1.0, 0.0, 1.0));
    let red = nested_pass(GREEN, vec4(1.0, 0.0, 0.0, 1.0));
    let node = uniform_texture(&green.texture());
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(node.node().xyz());
    let scene = Scene::new();
    scene.add(&quad(material, 0.0));
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [0.0, 1.0, 0.0]);
    node.set_value(&red.texture());
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [1.0, 0.0, 0.0]);
}

/// The held texture's uv matrix is read at the draw, not at the swap.
#[test]
fn uniform_texture_follows_the_uv_matrix() {
    let mut renderer = renderer(false);
    let mut camera = camera();
    let map = Texture::new(2, 1, Some(vec![255, 0, 0, 255, 0, 255, 0, 255]));
    map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(uniform_texture(&map).sample(vec2(0.25, 0.5)).xyz());
    let scene = Scene::new();
    scene.add(&quad(material, 0.0));
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [1.0, 0.0, 0.0]);
    map.set_offset(0.5, 0.0);
    renderer.render(&scene, &mut camera);
    assert_near(middle(&mut renderer), [0.0, 1.0, 0.0]);
}
