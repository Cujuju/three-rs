pub mod canopy;
pub mod fireflies;
pub mod rain;
pub mod streaks;

use std::rc::Rc;
use three_rs::geometries::plane_geometry;
use three_rs::lights::{LightNodeRegistration, ShadowMapType};
use three_rs::nodes::tsl::if_then;
use three_rs::{
    Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PointLight, Renderer, Scene, Vector3,
};

pub const HALF_HEIGHT: f64 = 4.0;
/// Below this level a lamp is treated as dark during a fade.
pub const DARK_CUTOFF: f64 = 1.0;
pub const LAMP_POWER: f64 = 12.0;

pub struct App {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub canopy: canopy::Canopy,
    pub rain: rain::Rain,
    pub streaks: streaks::Streaks,
    pub swarm: ObjectRef,
    pub lamps: [ObjectRef; 3],
    _registration: LightNodeRegistration,
}

impl App {
    pub fn new() -> Self {
        let registration = PointLight::register_node(|light| {
            let active = light.intensity().greater_than(DARK_CUTOFF);
            vec![if_then(active, light.setup_builtin())]
        });
        let scene = Scene::new();
        let mut camera = OrthographicCamera::new(
            -HALF_HEIGHT,
            HALF_HEIGHT,
            HALF_HEIGHT,
            -HALF_HEIGHT,
            0.1,
            20.0,
        );
        camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
        camera.look_at(&Vector3::ZERO);
        let wall = Mesh::new(
            Rc::new(plane_geometry(16.0, 10.0, 1, 1)),
            MeshBasicNodeMaterial::standard(Color::from_hex(0x676482), 0.95, 0.0),
        );
        wall.borrow_mut().receive_shadow = true;
        scene.add(&wall);

        let sun = DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 3.0);
        {
            let mut object = sun.borrow_mut();
            object.position.set(0.0, 5.0, 4.0);
            object.cast_shadow = true;
            let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
            shadow.map_size.set(1024.0, 1024.0);
            shadow.camera.set_bounds(-8.0, 8.0, 8.0, -8.0);
            shadow.bias = -0.0005;
        }
        scene.add(&sun);
        let lamps = [(-2.5, 0xff6010), (0.0, 0x10ff60), (2.5, 0x1060ff)].map(|(x, color)| {
            let lamp = PointLight::new(Color::from_hex(color), 0.0, 4.0);
            lamp.borrow_mut().position.set(x, -1.8, 1.5);
            scene.add(&lamp);
            lamp
        });
        let canopy = canopy::Canopy::new();
        let rain = rain::Rain::new();
        scene.add(&canopy.mesh);
        scene.add(&rain.mesh);
        let streaks = streaks::Streaks::new();
        scene.add(&streaks.lines);
        let swarm = fireflies::fireflies();
        scene.add(&swarm);
        Self {
            scene,
            camera,
            canopy,
            rain,
            streaks,
            swarm,
            lamps,
            _registration: registration,
        }
    }

    pub fn resize(&mut self, renderer: &mut Renderer, width: f64, height: f64) {
        renderer.set_size(width, height);
        renderer.shadow_map_enabled = true;
        renderer.shadow_map_type = ShadowMapType::Basic;
        self.camera.right = HALF_HEIGHT * width / height;
        self.camera.left = -self.camera.right;
        self.camera.update_projection_matrix();
    }

    pub fn update(&self, renderer: &mut Renderer, phase: f64) {
        self.canopy.phase.set(vec![phase]);
        self.rain.update(renderer, phase);
        self.streaks.set(phase / std::f64::consts::TAU, 0.6, 0.75);
        for (i, lamp) in self.lamps.iter().enumerate() {
            let power = (phase + i as f64 * std::f64::consts::TAU / 3.0)
                .cos()
                .max(0.0);
            lamp.borrow_mut().light_mut().unwrap().light.intensity = LAMP_POWER * power;
        }
    }

    pub fn render(&mut self, renderer: &mut Renderer) {
        renderer.render(&self.scene, &mut self.camera);
    }

    pub fn dispose(self, renderer: &mut Renderer) {
        renderer.dispose_storage_buffer(&self.rain.transforms);
        renderer.dispose_storage_buffer(&self.rain.offsets);
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
