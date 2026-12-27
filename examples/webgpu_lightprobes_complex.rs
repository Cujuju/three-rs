//! Port of `three.js/examples/webgpu_lightprobes_complex.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Two furnished rooms with a doorway between them, a warm point light in one
//! and a cool one in the other. Each room has a [`LightProbeGrid`] of its own,
//! and the two are baked in turns, pass by pass, so that each bounce also
//! carries the other room's light through the doorway.
//!
//! The page's `Light Probes` panel is [`App::params`]: `enabled` and
//! `show_probes` are read by every frame, and [`bake`] applies the others.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::LightProbeGridHelper;
use three_rs::addons::lighting::{LightProbeGrid, LightProbeGridBakeOptions};
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::geometries::{
    box_geometry, cone_geometry, cylinder_geometry, plane_geometry, sphere_geometry,
    torus_knot_geometry,
};
use three_rs::lights::PointLight;
use three_rs::materials::{Side, ToneMapping};
use three_rs::{
    Background, Color, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
pub const DPR: f64 = 1.0;

/// The page's `params`.
pub struct Params {
    pub enabled: bool,
    pub show_probes: bool,
    pub resolution: u32,
    pub bounces: u32,
    pub light_intensity: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    /// `warmLight` and `coolLight`.
    pub lights: [ObjectRef; 2],
    /// `probesLeft` and `probesRight`.
    pub probes: Option<[LightProbeGrid; 2]>,
    /// `probesHelperLeft` and `probesHelperRight`.
    pub probes_helpers: Option<[LightProbeGridHelper; 2]>,
    pub params: Params,
}

/// `new THREE.MeshStandardMaterial( { color } )`.
fn standard(color: u32) -> MeshBasicNodeMaterial {
    MeshStandardNodeMaterial::standard(Color::from_hex(color), 1.0, 0.0)
}

/// A mesh that casts and receives shadows, as all but the walls and the
/// table's legs do.
fn add(
    scene: &Scene,
    geometry: &Rc<BufferGeometry>,
    material: &MeshBasicNodeMaterial,
    position: (f64, f64, f64),
) -> ObjectRef {
    let mesh = Mesh::new(geometry.clone(), material.clone());
    {
        let mut object = mesh.borrow_mut();
        object.position.set(position.0, position.1, position.2);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&mesh);
    mesh
}

fn cuboid(width: f64, height: f64, depth: f64) -> Rc<BufferGeometry> {
    Rc::new(box_geometry(width, height, depth, 1, 1, 1))
}

fn point_light(scene: &Scene, color: u32, x: f64) -> ObjectRef {
    let light = PointLight::new(Color::from_hex(color), 30.0, 0.0);
    {
        let mut object = light.borrow_mut();
        object.position.set(x, 4.5, 0.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(256.0, 256.0);
        shadow.radius = 6.0;
        shadow.bias = -0.002;
        shadow.normal_bias = 0.05;
    }
    scene.add(&light);
    light
}

pub fn init() -> App {
    use std::f64::consts::FRAC_PI_2;

    // Camera

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 2.5, 16.0);

    // Scene

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x111111)));

    // Materials

    let mut wall_material = standard(0xcccccc);
    wall_material.side = Side::Back;
    let white_material = standard(0xeeeeee);

    // Room shell: x=-8 to 8, z=-4 to 4, y=0 to 5

    let room = add(
        &scene,
        &cuboid(16.0, 5.0, 8.0),
        &wall_material,
        (0.0, 2.5, 0.0),
    );
    room.borrow_mut().cast_shadow = false;

    // The red wall and the blue wall
    for (color, x, rotation) in [(0xdd2200, -7.99, FRAC_PI_2), (0x0044ff, 7.99, -FRAC_PI_2)] {
        let wall = Mesh::new(Rc::new(plane_geometry(8.0, 5.0, 1, 1)), standard(color));
        {
            let mut object = wall.borrow_mut();
            object.set_rotation(0.0, rotation, 0.0);
            object.position.set(x, 2.5, 0.0);
        }
        scene.add(&wall);
    }

    // Dividing wall at x=0 with doorway

    let mut divider_material = standard(0xcccccc);
    divider_material.shadow_side = Some(Side::Front);
    let divider = &divider_material;
    let doorway_half_gap = 1.25;
    let depth = 4.0 - doorway_half_gap;
    let z = doorway_half_gap + depth / 2.0;

    // Left section (z = -4 to -1.25), right section (z = 1.25 to 4)
    add(&scene, &cuboid(0.3, 5.0, depth), divider, (0.0, 2.5, -z));
    add(&scene, &cuboid(0.3, 5.0, depth), divider, (0.0, 2.5, z));
    // Lintel above doorway
    let lintel = cuboid(0.3, 1.2, doorway_half_gap * 2.0);
    add(&scene, &lintel, divider, (0.0, 4.4, 0.0));

    // Left room objects

    // Columns
    let column = Rc::new(cylinder_geometry(0.3, 0.3, 4.0, 16));
    let columns = |xs: [f64; 2]| {
        for x in xs {
            for z in [-2.5, 2.5] {
                add(&scene, &column, &white_material, (x, 2.0, z));
            }
        }
    };
    columns([-6.0, -2.0]);

    // Table with golden sphere
    let table_material = standard(0x886644);
    add(
        &scene,
        &cuboid(2.4, 0.12, 1.4),
        &table_material,
        (-4.0, 1.0, 0.0),
    );

    let leg_geometry = cuboid(0.1, 1.0, 0.1);
    for x in [-5.05, -2.95] {
        for z in [-0.55, 0.55] {
            let leg = add(&scene, &leg_geometry, &table_material, (x, 0.5, z));
            leg.borrow_mut().receive_shadow = false;
        }
    }

    let mut gold = MeshStandardNodeMaterial::standard(Color::from_hex(0xffd700), 0.4, 0.3);
    gold.shadow_side = Some(Side::Front);
    add(
        &scene,
        &Rc::new(sphere_geometry(0.35, 32, 32)),
        &gold,
        (-4.0, 1.41, 0.0),
    );

    // Stepped blocks near red wall
    let white = &white_material;
    add(&scene, &cuboid(1.5, 0.5, 1.0), white, (-7.0, 0.25, 0.0));
    add(&scene, &cuboid(1.0, 1.0, 1.0), white, (-7.0, 0.5, 0.0));
    add(&scene, &cuboid(0.5, 1.5, 1.0), white, (-7.0, 0.75, 0.0));

    // Right room objects

    // Columns
    columns([2.0, 6.0]);

    // Pedestal with torus knot
    add(&scene, &cuboid(0.8, 1.2, 0.8), white, (4.0, 0.6, 0.0));
    add(
        &scene,
        &Rc::new(torus_knot_geometry(0.3, 0.1, 64, 16, 2.0, 3.0)),
        &MeshStandardNodeMaterial::standard(Color::from_hex(0xff44aa), 0.5, 0.2),
        (4.0, 1.65, 0.0),
    );

    // Tall cone sculpture
    add(
        &scene,
        &Rc::new(cone_geometry(0.4, 2.5, 5, 1)),
        white,
        (6.5, 1.25, -1.5),
    );

    // Lights

    // Warm point light in left room, cool point light in right room
    let lights = [
        point_light(&scene, 0xffaa44, -4.0),
        point_light(&scene, 0x88bbff, 4.0),
    ];

    // Renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.0;

    // Controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 2.5, 0.0);
    let _ = controls.update(&mut camera, None);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        lights,
        probes: None,
        probes_helpers: None,
        params: Params {
            enabled: true,
            show_probes: false,
            resolution: 6,
            bounces: 3,
            light_intensity: 30.0,
        },
    };
    bake(&mut app);
    app
}

/// The page's `bake( resolution )`: two new grids of `params.resolution`
/// probes a side.
pub fn bake(app: &mut App) {
    let params = &app.params;
    for light in &app.lights {
        if let Some(light) = light.borrow_mut().light_mut() {
            light.light.intensity = params.light_intensity;
        }
    }

    // Remove both volumes before baking to prevent feedback
    for probes in app.probes.take().iter().flatten() {
        app.scene.remove(&probes.object());
    }

    // Each volume lights its own room.
    let resolution = params.resolution;
    let probes = [-4.0, 4.0].map(|x| {
        let probes =
            LightProbeGrid::with_resolution(8.0, 5.0, 8.0, (resolution, resolution, resolution))
                .unwrap();
        probes.object().borrow_mut().position.set(x, 2.5, 0.0);
        probes
    });

    // Keep the helper spheres out of the cubemap captures.
    for helper in app.probes_helpers.iter().flatten() {
        helper.node.borrow_mut().visible = false;
    }

    // Add both volumes after the direct light pass, so that each bounce pass
    // also sees the other room through the doorway.
    let mut options = LightProbeGridBakeOptions::default();
    options.cubemap_size = 32;
    options.near = 0.05;
    options.far = 20.0;
    for pass in 0..=params.bounces {
        options.pass = pass;
        for probes in &probes {
            probes
                .bake(&mut app.renderer, &app.scene, &options)
                .unwrap();
        }
        if pass == 0 {
            for probes in &probes {
                app.scene.add(&probes.object());
            }
        }
    }

    for probes in &probes {
        probes.object().borrow_mut().visible = params.enabled;
    }

    // Update debug visualization
    match &mut app.probes_helpers {
        Some(helpers) => {
            for (helper, probes) in helpers.iter_mut().zip(&probes) {
                helper.probes = probes.clone();
                helper.update();
                helper.node.borrow_mut().visible = params.show_probes;
            }
        }
        None => {
            let helpers = probes.each_ref().map(|probes| {
                let helper = LightProbeGridHelper::new(probes);
                helper.node.borrow_mut().visible = params.show_probes;
                app.scene.add(&helper.node);
                helper
            });
            app.probes_helpers = Some(helpers);
        }
    }
    app.probes = Some(probes);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    for probes in app.probes.iter().flatten() {
        probes.object().borrow_mut().visible = app.params.enabled;
    }
    for helper in app.probes_helpers.iter().flatten() {
        helper.node.borrow_mut().visible = app.params.show_probes;
    }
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

    // A second argument shows the probes.
    app.params.show_probes = std::env::args().nth(2).is_some();
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_lightprobes_complex.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
