//! Port of `three.js/examples/webgpu_custom_fog.html`: half a million
//! instanced trees on an eroded mountain range, in an animated valley fog. The
//! sun is a directional light whose shadow map is redrawn only when it moves,
//! and the sky it hangs in is baked into the scene's environment.

use three_rs::addons::controls::{FirstPersonControls, OrbitControls};
use three_rs::addons::generators::{
    ForestGenerator, ForestGeneratorParameters, TerrainGenerator, TerrainGeneratorParameters,
};
use three_rs::addons::objects::SkyMesh;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    call, color, density_fog_factor, fog, inline_fn, mix, normal_world, position_world, time,
    tri_noise_3d, uniform, FogNode,
};
use three_rs::nodes::{NodeRef, Type, UniformGroup, UniformSource};
use three_rs::{
    Background, Color, DirectionalLight, ObjectRef, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Timer, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.;
pub const INNER_HEIGHT: f64 = 500.;
pub const DPR: f64 = 1.;

/// The fog's `scene.fogNode` and `scene.backgroundNode`, with the uniforms the
/// GUI sets.
pub struct ValleyFog {
    pub fog_node: FogNode,
    pub background_node: NodeRef,
    /// The world height the fog is solid below.
    pub fog_base: SettableValue,
    /// The world height the fog fades out by.
    pub fog_top: SettableValue,
    /// The distance haze's density.
    pub haze: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: FirstPersonControls,
    pub terrain: TerrainGenerator,
    pub forest: ForestGenerator,
    pub fog: ValleyFog,
    pub sun_light: ObjectRef,
    pub sky: SkyMesh,
    env_scene: Scene,
    environment: PmremEnvironment,
    timer: Timer,
}

/// `uniform( value ).setGroup( renderGroup )`.
fn render_uniform(value: f64) -> (NodeRef, SettableValue) {
    let cell = SettableValue::new(vec![value]);
    let node = uniform(
        UniformSource::Settable(cell.clone()),
        Type::F32,
        UniformGroup::Render,
        None,
    );
    (node, cell)
}

/// A two-octave `triNoise3D` haze, solid below `fogBase` and gone by `fogTop`,
/// with the noise lifting and dropping its top edge, plus a distance haze.
pub fn valley_fog() -> ValleyFog {
    let sky_color = color(0xf0f5f5);
    let ground_color = color(0xd0dee7);

    let (base, fog_base) = render_uniform(-20.);
    let (top, fog_top) = render_uniform(55.);
    let (density, haze) = render_uniform(0.0012);

    let fog_noise_a = tri_noise_3d(position_world().mul(0.005), 0.2, time());
    let fog_noise_b = tri_noise_3d(position_world().mul(0.01), 0.2, time().mul(1.2));
    let fog_noise = fog_noise_a.add(fog_noise_b);

    let top = top.add(fog_noise.sub(0.7).mul(22.));
    let ground_fog_area = top
        .sub(position_world().y())
        .div(top.sub(base))
        .clamp(0., 1.)
        .mul(0.98);
    let fog_area = ground_fog_area
        .one_minus()
        .mul(density_fog_factor(density).one_minus())
        .one_minus();

    ValleyFog {
        fog_node: fog(ground_color.clone(), fog_area),
        // `normalWorld` is built with the material that reads it, and the
        // skybox is `BackSide`: its normals point in, so the gradient towards
        // the sky colour is below the horizon. The `Fn` keeps it that way.
        background_node: call(
            &inline_fn(0, Type::Vec3, move |_| {
                mix(
                    ground_color.clone(),
                    sky_color.clone(),
                    normal_world().y().max(0.),
                )
            }),
            Vec::new(),
        ),
        fog_base,
        fog_top,
        haze,
    }
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.62;
    renderer.shadow_map_enabled = true;

    let camera = PerspectiveCamera::new(45., INNER_WIDTH / INNER_HEIGHT, 1., 20000.);
    camera.node.borrow_mut().position.set(-50., 88., 230.);

    let mut scene = Scene::new();
    scene.environment_intensity = 0.16;

    // The sky lights the scene and is not in it: the background is the fog's
    // own gradient.
    let sky = SkyMesh::new();
    sky.mesh.borrow_mut().scale.set_scalar(10000.);
    sky.rayleigh.set(vec![2.]);
    sky.mie_coefficient.set(vec![0.03]);
    sky.mie_directional_g.set(vec![0.88]);
    sky.show_sun_disc.set(vec![0.]);
    let mut env_scene = Scene::new();
    env_scene.add(&sky.mesh);

    let fog = valley_fog();
    scene.fog_node = Some(fog.fog_node.clone());
    scene.background = Some(Background::Node(fog.background_node.clone()));

    let mut terrain = TerrainGenerator::new(TerrainGeneratorParameters {
        seed: 1,
        size: 900.,
        segments: 512,
        frequency: 0.0065,
        height_scale: 150.,
        erosion: 0.7,
        valley_bias: 1.2,
        ..Default::default()
    });
    let mut forest = ForestGenerator::new(ForestGeneratorParameters {
        count: 500_000,
        cast_shadow: true,
        ..Default::default()
    });
    scene.add(&terrain.build());
    scene.add(&forest.build(&terrain));

    let sun_light = DirectionalLight::new(Color::from_hex(0xffffff), 1.);
    {
        let mut light = sun_light.borrow_mut();
        light.cast_shadow = true;
        let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_bounds(-420., 420., 420., -420.);
        shadow.camera.set_near(200.);
        shadow.camera.set_far(1800.);
        shadow.map_size.set(4096., 4096.);
        shadow.bias = -0.0004;
        shadow.normal_bias = 0.15;
        // The scene is static: only a moved sun redraws the map.
        shadow.auto_update = false;
    }
    scene.add(&sun_light);

    place_sun(11., 150., &sky, &sun_light);
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut env_scene, 0.).unwrap();
    scene.environment = Some(environment.handle());

    let mut controls = FirstPersonControls::new(&camera.node);
    controls.movement_speed = 20.;
    controls.look_speed = 0.2;
    controls.look_at(&camera.node, &Vector3::new(0., 5., -120.));

    App {
        renderer,
        scene,
        camera,
        controls,
        terrain,
        forest,
        fog,
        sun_light,
        sky,
        env_scene,
        environment,
        timer: Timer::new(),
    }
}

/// `updateSun()` up to the environment: turns the sky and the key light to the
/// sun, dims and warms the light near the horizon, and asks for a new shadow
/// map.
fn place_sun(elevation: f64, azimuth: f64, sky: &SkyMesh, sun_light: &ObjectRef) {
    let mut sun = Vector3::default();
    sun.set_from_spherical_coords(1., (90. - elevation).to_radians(), azimuth.to_radians());
    sky.sun_position.set(sun.to_array().to_vec());

    let transmittance = elevation.to_radians().sin().max(0.).sqrt();
    let mut color = Color::from_hex(0xff7a2f);
    color.lerp(&Color::from_hex(0xfff2e0), transmittance);

    let mut object = sun_light.borrow_mut();
    object.position = *sun.multiply_scalar(900.);
    let light = object.light_mut().unwrap();
    light.light.color = color;
    light.light.intensity = 11. * transmittance + 0.3;
    light.shadow.as_mut().unwrap().needs_update = true;
}

impl App {
    /// The GUI's elevation and azimuth, in degrees: `updateSun()`.
    pub fn update_sun(&mut self, elevation: f64, azimuth: f64) {
        place_sun(elevation, azimuth, &self.sky, &self.sun_light);
        self.environment
            .rebuild_from_scene(&mut self.renderer, &mut self.env_scene, 0.)
            .unwrap();
    }

    /// `newSeed()`: the next seed, with whatever `terrain.parameters` holds.
    pub fn new_seed(&mut self) {
        self.terrain.parameters.seed += 1;
        self.generate();
    }

    /// `generate()`: a new terrain, and the forest that sits on it.
    pub fn generate(&mut self) {
        for group in [&self.terrain.group, &self.forest.group] {
            self.scene.remove(group.as_ref().unwrap());
        }
        self.scene.add(&self.terrain.build());
        self.scene.add(&self.forest.build(&self.terrain));
        let mut light = self.sun_light.borrow_mut();
        light
            .light_mut()
            .unwrap()
            .shadow
            .as_mut()
            .unwrap()
            .needs_update = true;
    }
}

pub fn animate(app: &mut App) {
    let delta = app.timer.update().get_delta();
    app.controls.update(&app.camera.node, delta);
    // Drives the forest's distance cull.
    app.forest
        .set_camera_position(&app.camera.node.borrow().position);
    app.renderer.render(&app.scene, &mut app.camera);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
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
        .unwrap_or_else(|| "target/webgpu_custom_fog.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
}
