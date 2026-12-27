//! `viewportDepthTexture()` on the canvas depth buffers a renderer can have.
//!
//! With `stencil: true` the canvas depth buffer is then `depth24plus-stencil8`, and the viewport
//! depth copy takes the same format (a texture-to-texture copy needs it). A
//! combined depth-stencil texture can only be bound as `texture_depth_2d`
//! through a view of its depth aspect alone; a view of both aspects fails
//! bind-group validation, so the frame below would not render.

use std::rc::Rc;

use three_rs::nodes::display::viewport_depth_texture;
use three_rs::nodes::tsl::vec3_join;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    RenderTarget, Renderer, RendererParameters, Scene,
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
/// is the depth the red one left.
fn scene() -> (Scene, OrthographicCamera) {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.object.position.z = 10.0;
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
    (scene, camera)
}

fn renderer(parameters: RendererParameters) -> Renderer {
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer
}

/// The one colour of a canvas that is a grey: neither the red quad's nor the
/// black of a depth texture nothing was copied into.
fn grey(renderer: &mut Renderer) -> u8 {
    let (w, h, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    assert_eq!((w, h), (W, H));
    let first = [pixels[0], pixels[1], pixels[2]];
    let [r, g, b] = first;
    assert!(
        r == g && g == b && r > 0 && r < 255,
        "pixel 0 is {first:?}, not a grey"
    );
    for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(&pixel[..3], &first, "pixel {i}");
    }
    r
}

#[test]
fn viewport_depth_reads_a_depth_stencil_buffer() {
    let mut parameters = RendererParameters::default();
    parameters.stencil = true;
    let mut renderer = renderer(parameters);
    let (scene, mut camera) = scene();
    renderer.render(&scene, &mut camera);
    grey(&mut renderer);
}

/// On an antialiased canvas the depth buffer is multisampled, and so is the
/// copy: `getTextureSampleData()` gives a depth texture with no render target
/// `renderer.currentSamples`. The frame is the single-sampled one's.
#[test]
fn viewport_depth_reads_a_multisampled_depth_buffer() {
    let mut greys = Vec::new();
    for antialias in [false, true] {
        for stencil in [false, true] {
            let mut parameters = RendererParameters::default();
            parameters.antialias = antialias;
            parameters.stencil = stencil;
            let mut renderer = renderer(parameters);
            let (scene, mut camera) = scene();
            // Twice: the second frame reuses the destination.
            renderer.render(&scene, &mut camera);
            renderer.render(&scene, &mut camera);
            greys.push(grey(&mut renderer));
        }
    }
    assert_eq!(greys, vec![greys[0]; 4]);
}

/// One material drawn on a multisampled canvas and into a single-sampled
/// render target, in turn: each pass has a program and a copy of its own kind.
#[test]
fn viewport_depth_follows_the_pass_it_is_drawn_in() {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = renderer(parameters);
    let (scene, mut camera) = scene();
    let target = RenderTarget::new(W, H);

    renderer.render(&scene, &mut camera);
    let before = grey(&mut renderer);
    for frame in 0..3 {
        let mut built = 0;
        for target in [Some(target.clone()), None] {
            renderer.set_render_target(target);
            renderer.render(&scene, &mut camera);
            built += renderer.info().build.programs_compiled;
        }
        assert_eq!(grey(&mut renderer), before);
        // The reading material's second program, on the first switch only.
        assert_eq!(built, u64::from(frame == 0), "frame {frame}");
    }
}
