//! Port of `three.js/examples/webgpu_baking_lightprobes.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! A torus knot in a room whose ceiling is the only thing that glows. A
//! [`LightProbeGridVoxelBaker`] voxelizes the scene and bakes its light into a
//! [`LightProbeGrid`] over the first twenty frames; there is no other light, so
//! the first frame shows the ceiling and nothing else.
//!
//! The progress bar and the `Reset` button are DOM on the page. The button is
//! [`reset`] here, and [`LightProbeGridVoxelBaker::progress`] is the bar.

use std::collections::VecDeque;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::lighting::{
    LightProbeGrid, LightProbeGridVoxelBaker, LightProbeGridVoxelBakerOptions,
};
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::geometries::{box_geometry, torus_knot_geometry};
use three_rs::materials::{MaterialKind, Side, ToneMapping};
use three_rs::math::Vector3;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Color, ColorSpace, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

/// `TorusKnotGeometry( 0.75, ...knot )`.
#[derive(Clone, Copy)]
pub struct Knot {
    pub tube: f64,
    pub tubular_segments: usize,
    pub radial_segments: usize,
    pub p: f64,
    pub q: f64,
}

const fn knot(tube: f64, tubular_segments: usize, radial_segments: usize, p: f64, q: f64) -> Knot {
    Knot {
        tube,
        tubular_segments,
        radial_segments,
        p,
        q,
    }
}

/// Thin enough for light to get between the strands. The sign of `q` picks the
/// twist that splits most quads along their short diagonal, which shades
/// smoother.
pub const KNOTS: [Knot; 6] = [
    knot(0.3, 128, 32, 1.0, -3.0),
    knot(0.26, 180, 28, 2.0, -3.0),
    knot(0.2, 224, 20, 2.0, -5.0),
    knot(0.23, 160, 24, 1.0, -4.0),
    knot(0.2, 220, 22, 3.0, 2.0),
    knot(0.18, 256, 20, 3.0, -4.0),
];

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub torus_knot: ObjectRef,
    pub room: ObjectRef,
    pub probe_baker: LightProbeGridVoxelBaker,
    knots: VecDeque<Knot>,
    random: DeterministicRandom,
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(70.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 4.5;

    let mut scene = Scene::new();

    // torus knot
    let torus_knot = Mesh::new(
        Rc::new(BufferGeometry::new()),
        MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff)),
    );
    scene.add(&torus_knot);

    // room, lit by its unlit emissive ceiling
    let materials = (0..6)
        .map(|i| {
            let mut material = if i == 2 {
                MeshBasicNodeMaterial::new()
            } else {
                MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff))
            };
            material.side = Side::Back;
            material
        })
        .collect();
    let room = Mesh::with_materials(Rc::new(box_geometry(3.0, 3.0, 3.0, 1, 1, 1)), materials);
    scene.add(&room);

    // light probe grid
    let probes = LightProbeGrid::with_resolution(3.0, 3.0, 3.0, (16, 16, 16)).unwrap();
    scene.add(&probes.object());

    let mut options = LightProbeGridVoxelBakerOptions::default();
    options.voxel_size = Some(3.0 / 64.0);
    options.rays = 512;
    options.bounces = 4;
    options.layers_per_frame = 4;
    options.seeds = vec![Vector3::new(1.3, 1.3, 1.3)];
    let probe_baker = LightProbeGridVoxelBaker::new(&probes, options).unwrap();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // The page makes its controls after `reset()`, which does not read the
    // camera.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        torus_knot,
        room,
        probe_baker,
        knots: KNOTS.into(),
        random: DeterministicRandom::new(),
    };
    reset(&mut app);
    app
}

/// The page's `reset()`: the next knot, new wall colors, and a new bake.
pub fn reset(app: &mut App) {
    let knot = app.knots.pop_front().expect("six knots");
    app.knots.push_back(knot);

    if let Some(mesh) = app.torus_knot.borrow_mut().mesh_mut() {
        mesh.geometry = Rc::new(torus_knot_geometry(
            0.75,
            knot.tube,
            knot.tubular_segments,
            knot.radial_segments,
            knot.p,
            knot.q,
        ));
    }

    if let Some(mesh) = app.room.borrow_mut().mesh_mut() {
        for material in &mut mesh.materials {
            if material.kind == MaterialKind::Lambert {
                let hex = (app.random.next() * f64::from(0xffffff)) as u32;
                material.color.set_hex(hex, ColorSpace::Srgb);
            } else {
                material.color.set_scalar(3.0);
            }
        }
    }

    app.probe_baker.voxelize_scene(&app.scene.node);
    app.probe_baker.start_bake(&mut app.renderer, &app.scene);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.probe_baker.step(&mut app.renderer);
    app.renderer.render(&mut app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());

    // The finished bake, or with a second argument that many frames.
    let frames = std::env::args().nth(2).map_or(20, |n| n.parse().unwrap());
    for _ in 0..frames {
        animate(&mut app);
    }
    println!(
        "{:.0}% baked, {:?}",
        app.probe_baker.progress() * 100.0,
        app.probe_baker.stats
    );

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_baking_lightprobes.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
