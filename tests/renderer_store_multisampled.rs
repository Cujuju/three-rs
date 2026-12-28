//! `RenderTarget.storeMultisampledColorBuffer`, `…DepthBuffer`,
//! `…StencilBuffer`, `resolveColorBuffer` and attached depth lifetime on the GPU.
//!
//! A discarded attachment is cleared by the next pass even when nothing asks
//! for a clear (`WebGPUBackend.beginRender()`), which is what makes the flag
//! observable: each test draws twice, the second time with `auto_clear` off,
//! and looks at whether the second pass still sees what the first one left.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::{StencilFunc, StencilOp};
use three_rs::nodes::display::viewport_texture;
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::{
    Color, DepthTexture, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene,
};

const SIZE: u32 = 16;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
/// The clear colour, distinct from both quads and from black.
const BLUE: [u8; 3] = [0, 0, 255];

const NEAR: f64 = 1.0;
const FAR: f64 = -1.0;

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::new(
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    )
}

/// A scene of one `2 × 2` quad at `( x, 0, z )`; the camera sees `[ -1, 1 ]²`,
/// so `x = -1` covers the left half and `x = 0` everything.
fn quad(rgb: [u8; 3], x: f64, z: f64, edit: impl FnOnce(&mut MeshBasicNodeMaterial)) -> Scene {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = color(rgb);
    edit(&mut material);
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.borrow_mut().position.set(x, 0.0, z);
    let scene = Scene::new();
    scene.add(&mesh);
    scene
}

struct Rig {
    renderer: Renderer,
    camera: OrthographicCamera,
}

impl Rig {
    /// Draw `first` with `auto_clear` on and `second` with it off, and return
    /// the centre pixels of the target's left and right halves.
    fn twice(&mut self, target: &RenderTarget, first: &Scene, second: &Scene) -> [[u8; 3]; 2] {
        self.renderer.set_clear_color(color(BLUE), 1.0);
        self.renderer.set_render_target(Some(target.clone()));
        self.renderer.auto_clear = true;
        self.renderer.render(first, &mut self.camera);
        self.renderer.auto_clear = false;
        self.renderer.render(second, &mut self.camera);
        self.renderer.auto_clear = true;
        self.renderer.set_render_target(None);
        self.halves(target)
    }

    fn halves(&mut self, target: &RenderTarget) -> [[u8; 3]; 2] {
        let (width, _, pixels) = self.renderer.read_target_pixels(target).unwrap();
        [SIZE / 4, SIZE * 3 / 4].map(|x| {
            let at = ((SIZE / 2 * width + x) * 4) as usize;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }
}

fn target(samples: u32) -> RenderTarget {
    let mut options = RenderTargetOptions::default();
    options.samples = samples;
    RenderTarget::new_with_options(SIZE, SIZE, options).unwrap()
}

fn attached_depth_after_resize(rig: &mut Rig) {
    let depth = DepthTexture::new();
    let owner = RenderTarget::new(SIZE / 2, SIZE / 2);
    owner.set_depth_texture(depth.clone());
    let borrower = RenderTarget::new(SIZE / 2, SIZE / 2);
    borrower.set_depth_texture(depth);
    let near_left = quad(RED, -1.0, NEAR, |_| {});
    let far = quad(GREEN, 0.0, FAR, |_| {});

    rig.renderer.set_render_target(Some(owner.clone()));
    rig.renderer.auto_clear = false;
    rig.renderer.render(&near_left, &mut rig.camera);
    rig.renderer.set_render_target(None);
    owner.set_size(SIZE, SIZE);
    rig.renderer.set_render_target(Some(owner.clone()));
    rig.renderer.render(&far, &mut rig.camera);
    rig.renderer.set_render_target(None);
    let resized = rig.halves(&owner);

    // Resizing the borrower must leave the owner's newly written depth intact.
    rig.renderer.set_clear_color(color(BLUE), 1.0);
    rig.renderer.auto_clear = true;
    rig.renderer.set_render_target(Some(owner.clone()));
    rig.renderer.render(&near_left, &mut rig.camera);
    borrower.set_size(SIZE, SIZE);
    rig.renderer.auto_clear = false;
    rig.renderer.render(&far, &mut rig.camera);
    rig.renderer.set_render_target(None);
    let preserved = rig.halves(&owner);

    // The warmed borrower draws first after the owner replaces the backing.
    rig.renderer.auto_clear = true;
    rig.renderer.set_render_target(Some(borrower.clone()));
    rig.renderer.render(&Scene::new(), &mut rig.camera);
    rig.renderer.set_render_target(None);
    owner.set_size(SIZE / 2, SIZE / 2);
    owner.set_size(SIZE, SIZE);
    rig.renderer.auto_clear = false;
    rig.renderer.set_render_target(Some(borrower.clone()));
    rig.renderer.render(&far, &mut rig.camera);
    rig.renderer.set_render_target(None);
    let borrower_first = rig.halves(&borrower);

    // A warmed borrower must load the owner's valid depth on subsequent draws.
    rig.renderer.auto_clear = true;
    rig.renderer.set_render_target(Some(borrower.clone()));
    rig.renderer.render(&Scene::new(), &mut rig.camera);
    rig.renderer.set_render_target(Some(owner));
    rig.renderer.render(&near_left, &mut rig.camera);
    rig.renderer.set_render_target(Some(borrower.clone()));
    rig.renderer.auto_clear = false;
    rig.renderer.render(&far, &mut rig.camera);
    rig.renderer.set_render_target(None);
    rig.renderer.auto_clear = true;
    assert_eq!(rig.halves(&borrower), [BLUE, GREEN], "shared depth");
    assert_eq!(
        (preserved, borrower_first),
        ([RED, GREEN], [GREEN, GREEN]),
        "owner after borrower resize, borrower after owner resize"
    );
    assert_eq!(resized, [GREEN, GREEN], "fresh depth after resize");
}

fn copied_depth_on_warmed_target(rig: &mut Rig) {
    let warmed = target(0);
    rig.renderer.set_render_target(Some(warmed.clone()));
    rig.renderer
        .render(&quad(RED, -1.0, NEAR, |_| {}), &mut rig.camera);
    let copied = DepthTexture::new();
    rig.renderer
        .copy_framebuffer_to_depth_texture(&copied)
        .unwrap();
    warmed.set_depth_texture(copied.clone());
    rig.renderer.auto_clear = false;
    rig.renderer
        .render(&quad(GREEN, 0.0, FAR, |_| {}), &mut rig.camera);
    rig.renderer.set_render_target(None);
    assert_eq!(rig.halves(&warmed), [RED, GREEN], "copied depth");

    // A new target still takes its per-target first clear, as in webgpu_deferred.
    let cold = target(0);
    cold.set_depth_texture(copied);
    rig.renderer.set_render_target(Some(cold.clone()));
    rig.renderer
        .render(&quad(GREEN, 0.0, FAR, |_| {}), &mut rig.camera);
    rig.renderer.set_render_target(None);
    rig.renderer.auto_clear = true;
    assert_eq!(rig.halves(&cold), [GREEN, GREEN], "first shared draw");
}

#[test]
fn render_target_attachment_lifetimes() {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera.update_matrix_world();
    let mut rig = Rig {
        renderer: Renderer::new(RendererParameters::default()).unwrap(),
        camera,
    };

    copied_depth_on_warmed_target(&mut rig);
    attached_depth_after_resize(&mut rig);

    // Colour: the first pass fills everything, the second only the left half.
    let fill = quad(RED, 0.0, NEAR, |_| {});
    let left = quad(GREEN, -1.0, NEAR, |m| m.depth_test = false);
    for (samples, store, right) in [
        (4, true, RED),
        // Discarded, then cleared to the last auto-clear's colour.
        (4, false, BLUE),
        // `sampleCount > 1` guards the discard.
        (0, false, RED),
    ] {
        let target = target(samples);
        target.set_store_multisampled_color_buffer(store);
        assert_eq!(
            rig.twice(&target, &fill, &left),
            [GREEN, right],
            "colour, samples {samples}, store {store}"
        );
    }

    // Depth: a near quad, then a far one that only an emptied depth buffer
    // lets through. Colour is stored throughout, so the flags are independent.
    let far = quad(GREEN, -1.0, FAR, |_| {});
    for (samples, store, left) in [(4, true, RED), (4, false, GREEN), (0, false, RED)] {
        let target = target(samples);
        target.set_store_multisampled_depth_buffer(store);
        assert_eq!(
            rig.twice(&target, &fill, &far),
            [left, RED],
            "depth, samples {samples}, store {store}"
        );
    }

    // Stencil: the first pass writes 1, the second draws where it still is.
    let mask = quad(RED, 0.0, NEAR, |m| {
        m.stencil_write = true;
        m.stencil_ref = 1;
        m.stencil_z_pass = StencilOp::Replace;
    });
    let masked = |z| {
        quad(GREEN, -1.0, z, |m| {
            m.stencil_write = true;
            m.stencil_ref = 1;
            m.stencil_func = StencilFunc::Equal;
        })
    };
    let (masked_near, masked_far) = (masked(NEAR), masked(FAR));
    for (samples, store, left) in [(4, true, GREEN), (4, false, RED), (0, false, GREEN)] {
        let target = target(samples);
        target.set_stencil_buffer(true);
        target.set_store_multisampled_stencil_buffer(store);
        assert_eq!(
            rig.twice(&target, &mask, &masked_near),
            [left, RED],
            "stencil, samples {samples}, store {store}"
        );
    }

    // One texture, two aspects: depth discarded and stencil kept means the far
    // quad passes both tests, so neither flag leaks into the other.
    let split = target(4);
    split.set_stencil_buffer(true);
    split.set_store_multisampled_depth_buffer(false);
    assert_eq!(rig.twice(&split, &mask, &masked_far), [GREEN, RED]);

    // Turning a flag back on after the target was drawn reallocates.
    let toggled = target(4);
    toggled.set_store_multisampled_color_buffer(false);
    assert_eq!(rig.twice(&toggled, &fill, &left), [GREEN, BLUE]);
    toggled.set_store_multisampled_color_buffer(true);
    assert_eq!(rig.twice(&toggled, &fill, &left), [GREEN, RED]);

    // Changing one flag leaves the other attachment's contents, and a new
    // depth buffer starts from the far plane without a clear.
    let changed = target(4);
    rig.twice(&changed, &fill, &fill);
    changed.set_store_multisampled_depth_buffer(false);
    changed.set_store_multisampled_depth_buffer(true);
    rig.renderer.set_render_target(Some(changed.clone()));
    rig.renderer.auto_clear = false;
    rig.renderer.render(&far, &mut rig.camera);
    rig.renderer.auto_clear = true;
    rig.renderer.set_render_target(None);
    assert_eq!(rig.halves(&changed), [GREEN, RED]);

    // An attached depth texture is not reallocated for a stencil buffer.
    let attached = target(4);
    rig.twice(&attached, &fill, &fill);
    attached.set_depth_texture(DepthTexture::new());
    rig.twice(&attached, &fill, &fill);
    attached.set_stencil_buffer(true);
    rig.renderer.set_render_target(Some(attached.clone()));
    rig.renderer.auto_clear = false;
    rig.renderer.render(&far, &mut rig.camera);
    rig.renderer.auto_clear = true;
    rig.renderer.set_render_target(None);
    assert_eq!(rig.halves(&attached), [RED, RED]);

    // `resolveColorBuffer = false`: the sampleable texture keeps what the last
    // resolving pass put there.
    let resolved = target(4);
    assert_eq!(rig.twice(&resolved, &fill, &fill), [RED, RED]);
    resolved.set_resolve_color_buffer(false);
    assert_eq!(rig.twice(&resolved, &left, &left), [RED, RED]);
    resolved.set_resolve_color_buffer(true);
    assert_eq!(rig.twice(&resolved, &left, &left), [GREEN, BLUE]);

    // A mid-pass framebuffer copy has to load what it interrupted. With the
    // flags on it works; with one off it fails loudly instead of drawing over
    // a cleared target.
    let reader = quad(RED, 0.0, NEAR, |m| {
        m.color_node = Some(viewport_texture().rgb());
        m.transparent = true;
    });
    let no_stencil = target(4);
    no_stencil.set_store_multisampled_stencil_buffer(false);
    rig.twice(&no_stencil, &fill, &reader);
    let discarding = target(4);
    discarding.set_store_multisampled_color_buffer(false);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        rig.twice(&discarding, &fill, &reader)
    }));
    assert!(failed.is_err(), "a split pass over a discarded buffer ran");
}
