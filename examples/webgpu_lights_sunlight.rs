//! Port of `three.js/examples/webgpu_lights_sunlight.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Things the page does that are easy to lose:
//!
//! * **`updateSun()` runs after `init()`**, from `renderer.init().then()`. It
//!   gives the light its colour, intensity and direction, the fog its colour,
//!   and renders the sky, alone in a scene of its own, into the environment.
//! * **`shadow.camera.far` is the shadow distance**, not a frustum to size: two
//!   cascades are fitted to the view camera each frame.
//! * **The sun is only in the shadow and the light.** `showSunDisc` is off, so
//!   the environment does not count it twice.
//! * **`MathUtils.seededRandom( 6 )` draws once itself**, before the towers.
//!
//! `renderer.inspector` draws nothing into the canvas; its parameters are
//! [`Params`] and the methods of [`App`].

use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;
use three_rs::addons::controls::{FirstPersonControls, OrbitControls};
use three_rs::addons::lights::SunLight;
use three_rs::addons::objects::SkyMesh;
use three_rs::core::Object3D;
use three_rs::math::math_utils::{deg_to_rad, SeededRandom};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    float, fog, mix, output_property, position_view, shadow_cascade_data, step, vec3, FogNode,
};
use three_rs::{
    box_geometry, plane_geometry, Color, Fog, InstancedMesh, Mesh, MeshStandardNodeMaterial,
    ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene, SceneFog, Timer,
    ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.;
pub const INNER_HEIGHT: f64 = 500.;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.;

/// The page's `params`.
#[derive(Clone, Debug)]
pub struct Params {
    pub show_cascades: bool,
    /// The maximum shadow distance.
    pub far: f64,
    /// The side of each cascade's square shadow map.
    pub resolution: f64,
    /// Degrees.
    pub azimuth: f64,
    /// Degrees above the horizon.
    pub elevation: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            show_cascades: false,
            far: 1000.,
            resolution: 2048.,
            azimuth: 135.,
            elevation: 10.,
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: FirstPersonControls,
    pub timer: Timer,
    pub sun_light: ObjectRef,
    pub sky: SkyMesh,
    pub params: Params,
    /// `sceneEnv`, where the sky is alone while `fromScene()` draws it.
    scene_env: Scene,
    /// `renderTarget`, the PMREM `updateSun()` last drew.
    environment: Option<PmremEnvironment>,
}

/// `tintCascades()`: tints each fragment by its cascade, using the data of the
/// built-in sun shadow node.
///
/// `scene_fog` is `scene.fog`, whose colour and range the tint has to come
/// before: the page returns the fogged output whole, so the port hands it to
/// [`fog`] as the colour at factor 1. The sun is the scene's only light, which
/// makes it light 0.
fn tint_cascades(scene_fog: &SceneFog) -> FogNode {
    let view_depth = position_view().z().negate();

    let mut cascade = float(0.);

    // `sunLight.shadow.getViewportCount()`.
    for i in 0..2 {
        cascade = cascade.add(step(shadow_cascade_data(0, i).y(), view_depth.clone()));
    }

    let tint = cascade
        .mul(1.2)
        .add(vec3(0., 4.2, 2.1))
        .cos()
        .mul(0.3)
        .add(0.7);

    // tint before the fog by wrapping the scene fog

    let scene_fog = scene_fog.node();

    fog(
        mix(
            output_property().xyz().mul(tint),
            scene_fog.color,
            scene_fog.factor,
        ),
        1.,
    )
}

impl App {
    /// `updateSun()`, and the `azimuth` and `elevation` controls' `onChange`.
    pub fn update_sun(&mut self) {
        let mut position = Vector3::ZERO;
        position.set_from_spherical_coords(
            1.,
            deg_to_rad(90. - self.params.elevation),
            deg_to_rad(self.params.azimuth),
        );

        // the sun light warms up and fades towards the horizon

        let daylight = f64::min(1., self.params.elevation / 30.);

        {
            let mut node = self.sun_light.borrow_mut();
            node.position = position;
            let light = &mut node.light_mut().unwrap().light;
            light.color.lerp_colors(
                &Color::from_hex(0xff8a3d),
                &Color::from_hex(0xfff2e3),
                daylight,
            );
            light.intensity = 3. + daylight * 2.;
        }

        let mut fog_color = Color::default();
        fog_color.lerp_colors(
            &Color::from_hex(0xd9a273),
            &Color::from_hex(0xd8e2ea),
            daylight,
        );
        self.scene.fog = Some(Fog::new(fog_color, 500., 4000.).into());

        self.sky.sun_position.set(position.to_array().to_vec());

        // light the scene with the sky itself

        self.scene_env.add(&self.sky.mesh);
        match &mut self.environment {
            // The page disposes of the last target and makes its like; drawing
            // into it again keeps the programs that read it.
            Some(environment) => environment
                .rebuild_from_scene(&mut self.renderer, &mut self.scene_env, 0.)
                .expect("three-rs: the sky's PMREM"),
            None => {
                let environment =
                    PmremEnvironment::from_scene(&mut self.renderer, &mut self.scene_env, 0.)
                        .expect("three-rs: the sky's PMREM");
                self.scene.environment = Some(environment.handle());
                self.environment = Some(environment);
            }
        }
        self.scene.add(&self.sky.mesh);
    }

    /// The `show cascades` control's `onChange`.
    pub fn set_show_cascades(&mut self, value: bool) {
        self.params.show_cascades = value;
        self.scene.fog_node = value.then(|| tint_cascades(self.scene.fog.as_ref().unwrap()));
    }

    /// The `shadow far` control's `onChange`.
    pub fn set_shadow_far(&mut self, value: f64) {
        self.params.far = value;
        let mut node = self.sun_light.borrow_mut();
        let shadow = node.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_far(value);
    }

    /// The `shadow resolution` control's `onChange`.
    pub fn set_shadow_resolution(&mut self, value: f64) {
        self.params.resolution = value;
        let mut node = self.sun_light.borrow_mut();
        let shadow = node.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(value, value);
    }
}

/// The page's `init()`, then the `updateSun()` that follows
/// `renderer.init()`.
pub fn init() -> App {
    let params = Params::default();

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0x000000), 500., 4000.).into());
    scene.environment_intensity = 0.5;

    let mut camera = PerspectiveCamera::new(60., INNER_WIDTH / INNER_HEIGHT, 0.5, 5000.);
    camera.node.borrow_mut().position.set(60., 8., 0.);
    camera.look_at(&Vector3::new(-60., 8., 0.));

    let mut options = RendererParameters::default();
    options.antialias = true;
    let mut renderer = Renderer::new(options).expect("three-rs: no WebGPU adapter");
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.6;

    let mut controls = FirstPersonControls::new(&camera.node);
    controls.movement_speed = 40.;
    controls.look_speed = 0.2;

    let timer = Timer::new();
    let scene_env = Scene::new();

    // sky and sun

    let sky = SkyMesh::new();
    sky.mesh.borrow_mut().scale.set_scalar(9000.);
    scene.add(&sky.mesh);

    sky.mie_coefficient.set(vec![0.0075]);
    sky.rayleigh.set(vec![2.]);
    // keep the clouds static, like the WebGL version
    sky.cloud_speed.set(vec![0.]);
    // the sun is represented by the light
    sky.show_sun_disc.set(vec![0.]);

    let sun_light = SunLight::new(Color::from_hex(0xffffff), 1.);
    {
        let mut node = sun_light.borrow_mut();
        node.cast_shadow = true;
        let shadow = node.light_mut().unwrap().shadow.as_mut().unwrap();
        // maximum shadow distance
        shadow.camera.set_far(params.far);
        shadow.map_size.set(params.resolution, params.resolution);
        shadow.normal_bias = 0.05;
    }
    scene.add(&sun_light);

    // ground

    let standard = |hex| MeshStandardNodeMaterial::standard(Color::from_hex(hex), 1., 0.);

    let ground = Mesh::new(
        Rc::new(plane_geometry(10000., 10000., 1, 1)),
        standard(0xa39f8e),
    );
    ground.borrow_mut().set_rotation(-FRAC_PI_2, 0., 0.);
    ground.borrow_mut().receive_shadow = true;
    scene.add(&ground);

    let mut dummy = Object3D::default();

    // an avenue of thin posts shows the shadow resolution from up close
    // all the way down to the shadow distance

    let posts = InstancedMesh::new(
        Rc::new(box_geometry(1., 10., 1., 1, 1, 1)),
        standard(0x475161),
        120,
    );
    {
        let mut node = posts.borrow_mut();
        node.cast_shadow = true;
        node.receive_shadow = true;
        let instances = node.payload.instanced_mesh_mut().unwrap();
        for i in 0..60 {
            for (j, side) in [-1., 1.].into_iter().enumerate() {
                dummy.position.set(30. - i as f64 * 17., 5., side * 13.);
                dummy.update_matrix();
                instances.set_matrix_at(i * 2 + j, &dummy.matrix);
            }
        }
    }
    scene.add(&posts);

    // towers for large shadows in the distance

    let towers = InstancedMesh::new(
        Rc::new(box_geometry(10., 1., 10., 1, 1, 1)),
        standard(0xffffff),
        60,
    );
    let tower_colors = [Color::from_hex(0x08d9d6), Color::from_hex(0xff2e63)];
    {
        let mut node = towers.borrow_mut();
        node.cast_shadow = true;
        node.receive_shadow = true;
        let instances = node.payload.instanced_mesh_mut().unwrap();

        let mut random = SeededRandom::new(6);
        random.draw();

        for i in 0..30 {
            for (j, side) in [-1., 1.].into_iter().enumerate() {
                let height = 20. + random.draw() * 40.;

                dummy.position.set(
                    -40. - i as f64 * 32. - random.draw() * 10.,
                    height / 2.,
                    side * (38. + random.draw() * 55.),
                );
                dummy.scale.y = height;
                dummy.update_matrix();

                let index = i * 2 + j;
                instances.set_matrix_at(index, &dummy.matrix);
                instances.set_color_at(index, &tower_colors[(i + j) % 2]);
            }
        }
    }
    scene.add(&towers);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        sun_light,
        sky,
        params,
        scene_env,
        environment: None,
    };

    // `renderer.init().then( updateSun )`.
    app.update_sun();

    app
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    app.controls.update(&app.camera.node, app.timer.get_delta());

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `resize` listener.
///
/// The rung harness never calls this, but the viewer and the browser shell do.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The page's controls are [`FirstPersonControls`], which the viewer does not
/// drive.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// See [`controls`].
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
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
        .unwrap_or_else(|| "target/webgpu_lights_sunlight.png".into());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
