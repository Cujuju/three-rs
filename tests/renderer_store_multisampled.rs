//! `RenderTarget.storeMultisampledColorBuffer`, `…DepthBuffer` and
//! `resolveColorBuffer` on the GPU.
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
use three_rs::nodes::display::viewport_shared_texture;
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::{
    Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters, Scene,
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

#[test]
fn the_store_flags_say_what_outlives_a_pass() {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();
    let mut rig = Rig {
        renderer: Renderer::new(RendererParameters::default()).unwrap(),
        camera,
    };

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

    // `autoClearColor` off: nothing asks for a clear, and the pass starts from
    // the clear colour all the same.
    let uncleared = target(4);
    uncleared.set_store_multisampled_color_buffer(false);
    rig.renderer.auto_clear_color = false;
    assert_eq!(rig.twice(&uncleared, &left, &left), [GREEN, BLUE]);
    rig.renderer.auto_clear_color = true;

    // A clone keeps the flags.
    let clone = uncleared.clone_target();
    assert!(!clone.store_multisampled_color_buffer() && clone.store_multisampled_depth_buffer());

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
        m.color_node = Some(viewport_shared_texture().xyz());
        m.transparent = true;
    });
    rig.twice(&target(4), &fill, &reader);
    let discarding = target(4);
    discarding.set_store_multisampled_color_buffer(false);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        rig.twice(&discarding, &fill, &reader)
    }));
    assert!(failed.is_err(), "a split pass over a discarded buffer ran");
}
