mod materials;
mod mesher;

use std::rc::Rc;
use three_rs::nodes::node::SettableValue;
use three_rs::{
    AmbientLight, Color, DirectionalLight, Fog, Mesh, PerspectiveCamera, Renderer, Scene, Vector3,
};

pub struct App {
    scene: Scene,
    camera: PerspectiveCamera,
    mesher: mesher::Mesher,
    clock: SettableValue,
    pub ground: materials::Ground,
}

impl App {
    pub fn new(renderer: &mut Renderer, width: f64, height: f64) -> Self {
        renderer.set_size(width, height);
        renderer.shadow_map_enabled = true;
        let mut camera = PerspectiveCamera::new(42.0, width / height, 0.1, 30.0);
        camera.node.borrow_mut().position.set(5.0, 4.5, 7.0);
        camera.look_at(&Vector3::ZERO);

        let mut scene = Scene::new();
        let sky = Color::from_hex(0xbadce6);
        scene.set_background(sky);
        scene.fog = Some(Fog::new(sky, 7.0, 15.0).into());
        scene.add(&AmbientLight::new(sky, 1.1));
        let sun = DirectionalLight::new(Color::from_hex(0xffebca), 3.0);
        {
            let mut light = sun.borrow_mut();
            light.position.set(-6.0, 4.0, -2.0);
            light.cast_shadow = true;
            light
                .payload
                .light_mut()
                .unwrap()
                .shadow
                .as_mut()
                .unwrap()
                .normal_bias = 0.015;
        }
        scene.add(&sun);

        let (mesher, geometry) = mesher::Mesher::new(renderer);
        let ground = materials::Ground::new();
        let island = Mesh::new(Rc::new(geometry), ground.material());
        {
            let mut mesh = island.borrow_mut();
            mesh.cast_shadow = true;
            mesh.receive_shadow = true;
        }
        scene.add(&island);
        let (sea, clock) = materials::water();
        scene.add(&sea);
        Self {
            scene,
            camera,
            mesher,
            clock,
            ground,
        }
    }

    pub fn warm_up(&mut self, renderer: &mut Renderer) {
        renderer.compile(&self.scene, &mut self.camera);
    }

    pub fn remesh(&self, renderer: &Renderer, uplift: f32) {
        self.mesher.dispatch(renderer, uplift);
    }

    pub fn render(&mut self, renderer: &mut Renderer, seconds: f64) {
        self.clock.set(vec![seconds]);
        renderer.render(&self.scene, &mut self.camera);
    }
}
