//! Port of `three.js/examples/webgpu_tsl_noise_smoothing.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A shaded sphere is dithered to black and white with one noise sample per
//! pixel, white noise on the left half and Hierarchical Hashed Weyl noise on
//! the right. A running average over the frames and a Gaussian blur over the
//! neighbours then bring the grey back, faster the better the noise is spread.
//!
//! # Two of each quad
//!
//! The page has two targets and swaps `history.value` and `current.value`
//! after every frame. A texture is part of a graph's identity in the port, so
//! there are two generating quads, two blurs and two display quads here, one
//! of each per target, with the same WGSL.
//!
//! The two captions and the frame counter are HTML and are not drawn.

use three_rs::addons::controls::OrbitControls;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    float, hash, hierarchical_hashed_weyl, interleaved_gradient_noise, mix, screen_coordinate,
    screen_size, screen_uv, texture_uv, uint, uniform_settable, vec2_join, vec3, vec3_join, vec4,
    vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::textures::{TextureFilter, TextureType};
use three_rs::{PerspectiveCamera, QuadMesh, RenderTarget, Renderer, RendererParameters, Texture};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `modes`: what is dithered, the sphere or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Sphere = 0,
    Uniform = 1,
}

/// `noises`: the noise of the right half.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noise {
    HierarchicalHashedWeyl,
    InterleavedGradientNoise,
}

/// `params`. The setters below are the panel's `onChange()` callbacks.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub mode: Mode,
    pub noise: Noise,
    pub pixel_size: f64,
    pub temporal_blur: bool,
    pub spatial_blur: bool,
    pub animate: bool,
}

/// `mode`, `index` and `blend`, the page's three `uniform()`s, as the nodes.
pub struct Uniforms {
    pub mode: NodeRef,
    pub index: NodeRef,
    pub blend: NodeRef,
}

pub struct App {
    pub renderer: Renderer,
    pub params: Params,
    /// The page's `targets`, never reversed: `current` says which is which.
    pub targets: [RenderTarget; 2],
    /// The target the last frame wrote.
    pub current: usize,
    /// `samples`, the number of frames accumulated.
    pub samples: u32,
    uniforms: Uniforms,
    mode: SettableValue,
    index: SettableValue,
    blend: SettableValue,
    /// `computeQuad`, by the target it writes.
    compute_quads: [QuadMesh; 2],
    /// `blurredDisplay`'s blur, by the target it reads.
    blurs: [GaussianBlurNode; 2],
    /// `displayQuad`, by the target it reads.
    display_quads: [QuadMesh; 2],
}

/// The same shaded sphere over a gradient in each half.
fn image() -> NodeRef {
    let p = vec2_join(vec![
        screen_uv()
            .x()
            .mul(2.0)
            .fract()
            .sub(0.5)
            .mul(screen_size().x().div(screen_size().y()).mul(0.5)),
        screen_uv().y().sub(0.5),
    ]);
    let r = float(0.3);
    let z = r.mul(r.clone()).sub(p.dot(p.clone()));
    let normal = vec3_join(vec![p.x(), p.y().negate(), z.max(0.0).sqrt()]).div(r.to(Type::Vec3));
    let shading = normal
        .dot(vec3(-0.5, 0.6, 0.6).normalize())
        .max(0.0)
        .mul(0.9)
        .add(0.03);
    z.greater_than(0.0)
        .select(shading, screen_uv().x().mul(2.0).fract().mul(0.5))
}

/// `createComputeNode()`: one sample per frame, accumulated with a running
/// average.
pub fn compute_node(history: &Texture, uniforms: &Uniforms, noise: Noise) -> NodeRef {
    let Uniforms { mode, index, blend } = uniforms;

    let left = screen_uv().x().less_than(0.5);
    let white = hash(
        screen_coordinate()
            .x()
            .to(Type::U32)
            .add(screen_coordinate().y().to(Type::U32).mul(uint(4096)))
            .add(index.mul(uint(16777259))),
    );
    let noise = match noise {
        Noise::HierarchicalHashedWeyl => {
            hierarchical_hashed_weyl(screen_coordinate(), index.clone(), 1)
        }
        // It scrolls diagonally per frame, wrapping the index to keep float
        // precision.
        Noise::InterleavedGradientNoise => interleaved_gradient_noise(
            screen_coordinate().add(index.modulo(uint(256)).to(Type::F32).mul(5.588238)),
        ),
    };

    let noise = left.select(white, noise);
    let sample = mode.equal(0.0).select(
        noise.less_than(image()).select(float(1.0), float(0.0)),
        noise,
    );
    let accumulated = mix(texture_uv(history, screen_uv()).x(), sample, blend.clone());
    vec4_join(vec![accumulated, float(0.0), float(0.0), float(1.0)])
}

/// `output( channel )`: the channel as a grey, with a line between the halves.
pub fn output(channel: NodeRef) -> NodeRef {
    let divider = screen_coordinate()
        .x()
        .sub(screen_size().x().mul(0.5))
        .abs()
        .less_than(1.0);
    divider.select(
        vec4(1.0, 0.3, 0.1, 1.0),
        vec4_join(vec![channel.to(Type::Vec3), float(1.0)]),
    )
}

fn quad(fragment_node: NodeRef) -> QuadMesh {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(fragment_node);
    QuadMesh::new(material)
}

fn compute_quads(targets: &[RenderTarget; 2], uniforms: &Uniforms, noise: Noise) -> [QuadMesh; 2] {
    [1, 0].map(|history| quad(compute_node(&targets[history].texture(), uniforms, noise)))
}

fn display_quads(
    targets: &[RenderTarget; 2],
    blurs: &[GaussianBlurNode; 2],
    spatial_blur: bool,
) -> [QuadMesh; 2] {
    [0, 1].map(|current| {
        quad(output(if spatial_blur {
            blurs[current].node().x()
        } else {
            texture_uv(&targets[current].texture(), screen_uv()).x()
        }))
    })
}

pub fn init() -> App {
    let params = Params {
        mode: Mode::Sphere,
        noise: Noise::HierarchicalHashedWeyl,
        pixel_size: 2.0,
        temporal_blur: true,
        spatial_blur: true,
        animate: true,
    };

    let (mode_node, mode) = uniform_settable(Type::F32, vec![f64::from(params.mode as u32)]);
    let (index_node, index) = uniform_settable(Type::U32, vec![0.0]);
    let (blend_node, blend) = uniform_settable(Type::F32, vec![1.0]);
    let uniforms = Uniforms {
        mode: mode_node,
        index: index_node,
        blend: blend_node,
    };

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);

    let targets = [0, 1].map(|_| {
        let mut options = RenderTargetOptions::default();
        options.texture_type = TextureType::Float;
        options.min_filter = TextureFilter::Nearest;
        options.mag_filter = TextureFilter::Nearest;
        options.depth_buffer = false;
        RenderTarget::new_with_options(1, 1, options).unwrap()
    });

    let compute_quads = compute_quads(&targets, &uniforms, params.noise);

    // sigma = 0 selects a sigma = 1 Gaussian with kernel radius 3

    let blurs = [0, 1].map(|current: usize| {
        gaussian_blur(
            &targets[current].texture(),
            None,
            0,
            GaussianBlurOptions::default(),
        )
    });
    let display_quads = display_quads(&targets, &blurs, params.spatial_blur);

    let mut app = App {
        renderer,
        params,
        targets,
        current: 1,
        samples: 0,
        uniforms,
        mode,
        index,
        blend,
        compute_quads,
        blurs,
        display_quads,
    };
    resize(&mut app, INNER_WIDTH, INNER_HEIGHT);
    app
}

/// The panel's `mode`.
pub fn set_mode(app: &mut App, mode: Mode) {
    app.params.mode = mode;
    app.mode.set(vec![f64::from(mode as u32)]);
    app.samples = 0;
}

/// The panel's `noise`.
pub fn set_noise(app: &mut App, noise: Noise) {
    app.params.noise = noise;
    app.compute_quads = compute_quads(&app.targets, &app.uniforms, noise);
    app.samples = 0;
}

/// The panel's `temporal blur`.
pub fn set_temporal_blur(app: &mut App, temporal_blur: bool) {
    app.params.temporal_blur = temporal_blur;
    app.samples = 0;
}

/// The panel's `spatial blur`.
pub fn set_spatial_blur(app: &mut App, spatial_blur: bool) {
    app.params.spatial_blur = spatial_blur;
    app.display_quads = display_quads(&app.targets, &app.blurs, spatial_blur);
}

/// The panel's `animate`.
pub fn set_animate(app: &mut App, animate: bool) {
    app.params.animate = animate;
    app.samples = 0;
}

/// The panel's `pixel size`, a whole number of pixels from 1 to 8.
pub fn set_pixel_size(app: &mut App, pixel_size: f64) {
    app.params.pixel_size = pixel_size;
    resize_targets(app);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    if app.samples == 0 {
        app.index.set(vec![0.0]);
    } else if app.params.animate {
        app.index.set(vec![app.index.get()[0] + 1.0]);
    }

    // temporal blur is a running average of every sample since the last reset

    app.samples += 1;
    app.blend.set(vec![if app.params.temporal_blur {
        1.0 / f64::from(app.samples)
    } else {
        1.0
    }]);

    // `targets.reverse()`, which the page does after the draws.
    app.current = 1 - app.current;
    let current = app.current;

    // Sampling a target allocates it in three; here the first frame's history
    // has to be allocated before it is read.
    app.renderer.init_render_target(&app.targets[1 - current]);
    app.renderer
        .set_render_target(Some(app.targets[current].clone()));
    app.renderer.render_quad(&app.compute_quads[current]);
    app.renderer.set_render_target(None);
    if app.params.spatial_blur {
        app.blurs[current].render(&mut app.renderer);
    }
    app.renderer.render_quad(&app.display_quads[current]);
}

/// The part of `onWindowResize()` after the canvas.
fn resize_targets(app: &mut App) {
    let (width, height) = app.renderer.drawing_buffer_size();
    for target in &app.targets {
        target.set_size(
            (f64::from(width) / app.params.pixel_size).ceil() as u32,
            (f64::from(height) / app.params.pixel_size).ceil() as u32,
        );
    }
    app.samples = 0;
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    resize_targets(app);
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

/// `webgpu_tsl_noise_smoothing [out.png] [frames]`: the frame after `frames`
/// samples, one unless given.
fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "target/webgpu_tsl_noise_smoothing.png".to_string());
    let frames = args.next().map_or(1, |n| n.parse().expect("a number"));
    for _ in 0..frames {
        animate(&mut app);
    }

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
