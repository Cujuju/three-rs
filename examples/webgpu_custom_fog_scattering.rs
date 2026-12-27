//! Port of `three.js/examples/webgpu_custom_fog_scattering.html`: bare trees in
//! exponential fog, where the light a distant trunk sends through the haze is
//! scattered. The scene is blurred at half size, and the fog's own factor,
//! from the pass's depth, says how much of the blur each pixel takes.

use std::cell::RefCell;
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use three_rs::addons::controls::{FirstPersonControls, OrbitControls};
use three_rs::addons::generators::{create_tree_material, TreeGenerator, TreeGeneratorParameters};
use three_rs::math::math_utils::SeededRandom;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    color, density_fog_factor_with_view_z, mix, position_local, smoothstep, uniform_settable,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::{
    pass, plane_geometry, Background, Color, DirectionalLight, FogExp2, HemisphereLight,
    InstancedMesh, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, Object3D, PassNode,
    PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene, Timer, Vector3,
};

pub const INNER_WIDTH: f64 = 800.;
pub const INNER_HEIGHT: f64 = 500.;
pub const DPR: f64 = 1.;

/// The fog and the background: a bright, cool haze the trunks dissolve into.
const HAZE: u32 = 0xc6cace;

/// The page's nodes over its scene pass.
pub struct Scattering {
    pub blurred: GaussianBlurNode,
    pub composite: NodeRef,
    /// `reference( 'density', 'float', scene.fog )`. A [`FogExp2`] is a plain
    /// value here, so [`App::set_density`] writes both.
    density: SettableValue,
    /// The GUI's "scattering factor": how far apart the blur's taps are.
    pub factor: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: FirstPersonControls,
    pub scene_pass: PassNode,
    pub scattering: Scattering,
    pub render_pipeline: RenderPipeline,
    scattering_enabled: bool,
    timer: Timer,
}

/// Dark bark, black where the trunk meets the ground.
pub fn tree_material() -> MeshStandardNodeMaterial {
    let mut material =
        create_tree_material(Some(color(0x302c28)), Some(Vector3::new(35., 2., 35.)));
    let bark = material.color_node.take().unwrap();
    material.color_node = Some(bark.mul(smoothstep(0., 0.5, position_local().y())));
    material
}

/// Bare deciduous trees with uneven crowns, gently curved trunks and fine
/// twigs: variant `v` of the page's ten.
pub fn tree_parameters(v: usize) -> TreeGeneratorParameters {
    let f = v as f64;
    TreeGeneratorParameters {
        taper: 0.94,
        taper_curve: 0.85,
        levels: 5,
        branch_angle: vec![62., 46., 38., 32.],
        angle_variance: 24.,
        length_ratio: 0.62,
        length_variance: 0.3,
        branch_length_falloff: 0.45,
        min_length: 0.04,
        droop: 0.08,
        up_pull: 0.18,
        gnarl: vec![0.045, 0.13, 0.2, 0.26, 0.3],
        section_length: 0.26,
        radial_segments: 7,
        radius_exponent: 2.,
        min_radius: 0.0007,
        root_flare: 0.5,
        flare_frac: 0.12,
        child_start: 0.22,
        seed: v as u32 + 1,
        trunk_length: 3.4 + f * 0.16,
        trunk_radius: 0.065 + f * 0.004,
        children: vec![7 + v % 3, 4, 3, 1],
        trunk_clear: 0.38 + (v % 4) as f64 * 0.05,
    }
}

/// The ten variants, 156 instances of them on a jittered grid, and two more
/// close to the camera to anchor the depth.
fn add_trees(scene: &mut Scene) {
    let material = tree_material();
    let mut generator = TreeGenerator::new(None);
    let variants: Vec<_> = (0..10)
        .map(|v| {
            generator.parameters = tree_parameters(v);
            Rc::new(generator.build_geometry())
        })
        .collect();

    let mut placements = vec![Vec::new(); variants.len()];
    let mut random = SeededRandom::new(25);
    // `MathUtils.seededRandom( 25 )` seeds the stream and draws from it.
    random.draw();
    let mut dummy = Object3D::default();
    let (cols, rows, spacing) = (13., 12., 1.9);
    for i in 0..cols as usize {
        for j in 0..rows as usize {
            let v = (random.draw() * variants.len() as f64).floor() as usize;
            let x = (i as f64 - cols / 2.) * spacing + (random.draw() - 0.5) * spacing * 1.4;
            let z =
                j as f64 * spacing - rows * spacing + 4.2 + (random.draw() - 0.5) * spacing * 1.4;
            dummy.position.set(x, 0., z);

            let scale = 0.7 + random.draw() * 0.65;
            let lean_x = (random.draw() - 0.5) * 0.08;
            let yaw = random.draw() * PI * 2.;
            let lean_z = (random.draw() - 0.5) * 0.08;
            dummy.set_rotation(lean_x, yaw, lean_z);
            let height = scale * (0.85 + random.draw() * 0.3);
            dummy.scale.set(scale, height, scale);
            dummy.update_matrix();
            placements[v].push(dummy.matrix);
        }
    }

    for (geometry, list) in variants.iter().zip(&placements) {
        let mesh = InstancedMesh::new(geometry.clone(), material.clone(), list.len());
        {
            let mut mesh = mesh.borrow_mut();
            let instances = mesh.payload.instanced_mesh_mut().unwrap();
            for (k, matrix) in list.iter().enumerate() {
                instances.set_matrix_at(k, matrix);
            }
            // Three computes it at the first frustum test; the port's test
            // takes the one tree's sphere when nobody has.
            instances.compute_bounding_sphere();
        }
        scene.add(&mesh);
    }

    for (x, z, scale, yaw, v) in [(-1.1, 4.9, 1.25, 1.1, 8), (1.5, 4., 1.1, 0.3, 5)] {
        let hero = Mesh::new(variants[v as usize].clone(), material.clone());
        {
            let mut hero = hero.borrow_mut();
            hero.position.set(x, 0., z);
            hero.set_rotation(0., yaw, 0.);
            hero.scale.set_scalar(scale);
        }
        scene.add(&hero);
    }
}

/// The page's post-processing: `mix( scene, blurred, fogFactor )`.
pub fn scatter(scene_pass: &PassNode) -> Scattering {
    let (density_node, density) = uniform_settable(Type::F32, vec![0.11]);
    let (factor_node, factor) = uniform_settable(Type::F32, vec![2.]);

    // Always at half size, for speed.
    let mut options = GaussianBlurOptions::default();
    options.resolution_scale = 0.5;
    let blurred = gaussian_blur(
        &scene_pass.texture(),
        // `vec2( scattering )`.
        Some(factor_node.to(Type::Vec2)),
        4,
        options,
    );

    let fog_factor = density_fog_factor_with_view_z(density_node, scene_pass.view_z_node("depth"));
    let composite = mix(
        scene_pass.texture_node("output"),
        blurred.node(),
        fog_factor,
    );
    Scattering {
        blurred,
        composite,
        density,
        factor,
    }
}

pub fn init() -> App {
    let camera = PerspectiveCamera::new(55., INNER_WIDTH / INNER_HEIGHT, 0.1, 120.);
    // About a person's eye height.
    camera.node.borrow_mut().position.set(0.4, 1.7, 9.);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(HAZE)));

    scene.add(&HemisphereLight::new(
        Color::from_hex(0xdce6ed),
        Color::from_hex(0x292521),
        1.5,
    ));
    let sky_light = DirectionalLight::new(Color::from_hex(0xdce6ed), 2.);
    sky_light.borrow_mut().position.set(-3., 8., 5.);
    scene.add(&sky_light);

    add_trees(&mut scene);

    let mut ground = plane_geometry(600., 600., 1, 1);
    ground.rotate_x(-FRAC_PI_2);
    let mut ground_material = MeshBasicNodeMaterial::new();
    ground_material.color = Color::from_hex(0x000000);
    scene.add(&Mesh::new(Rc::new(ground), ground_material));

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = FirstPersonControls::new(&camera.node);
    controls.movement_speed = 2.;
    controls.look_speed = 0.2;
    controls.look_at(&camera.node, &Vector3::new(-0.2, 1.7, -8.));

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    let scattering = scatter(&scene_pass);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        scene_pass,
        scattering,
        render_pipeline: RenderPipeline::new(),
        scattering_enabled: true,
        timer: Timer::new(),
    };
    app.set_density(0.11);
    app.set_scattering_enabled(true);
    app
}

impl App {
    /// The GUI's fog density, with `updateFogRange()`: the frustum ends where
    /// the fog leaves 0.1% of the scene's colour.
    pub fn set_density(&mut self, density: f64) {
        self.scene.borrow_mut().fog = Some(FogExp2::new(Color::from_hex(HAZE), density).into());
        self.scattering.density.set(vec![density]);
        let mut camera = self.camera.borrow_mut();
        camera.far = ((-(0.001_f64.ln())).sqrt() / density).min(120.);
        camera.update_projection_matrix();
    }

    /// The GUI's "enable scattering": the composite, or the pass alone.
    pub fn set_scattering_enabled(&mut self, enabled: bool) {
        self.scattering_enabled = enabled;
        self.render_pipeline.output_node = Some(if enabled {
            self.scattering.composite.clone()
        } else {
            self.scene_pass.texture_node("output")
        });
    }
}

pub fn animate(app: &mut App) {
    let delta = app.timer.update().get_delta();
    app.controls.update(&app.camera.borrow().node, delta);
    if app.scattering_enabled {
        // Draws the scene pass first, as its input.
        app.scattering.blurred.render(&mut app.renderer);
    }
    app.render_pipeline.render(&mut app.renderer);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

pub fn controls(_: &mut App) -> Option<&mut OrbitControls> {
    None
}

pub fn controls_and_camera(_: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);
    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_custom_fog_scattering.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
}
