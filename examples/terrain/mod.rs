mod materials;
mod mesher;
pub use mesher::SEABED;

use three_rs::nodes::node::SettableValue;
use three_rs::{
    AmbientLight, Color, DirectionalLight, Fog, Mesh, PerspectiveCamera, Renderer, Scene, Vector3,
};

pub struct App {
    scene: Scene,
    camera: PerspectiveCamera,
    pub mesher: mesher::Mesher,
    pub west: three_rs::ObjectRef,
    pub east: three_rs::ObjectRef,
    clock: SettableValue,
    pub water_specular: SettableValue,
    pub ground: materials::Ground,
}

impl App {
    pub fn new(renderer: &mut Renderer, width: f64, height: f64) -> Self {
        renderer.set_size(width, height);
        renderer.shadow_map_enabled = true;
        let mut camera = PerspectiveCamera::new(42.0, width / height, 0.1, 30.0);
        camera.node.borrow_mut().position.set(0.0, 5.5, 8.0);
        camera.look_at(&Vector3::ZERO);

        let mut scene = Scene::new();
        let sky = Color::from_hex(0xbadce6);
        scene.set_background(sky);
        scene.fog = Some(Fog::new(sky, 7.0, 15.0).into());
        scene.add(&AmbientLight::new(sky, 1.1));
        let sun = DirectionalLight::new(Color::from_hex(0xffebca), 3.0);
        {
            let mut light = sun.borrow_mut();
            light.position.set(-8.0, 3.0, 0.0);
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

        let mesher = mesher::Mesher::new(renderer);
        let ground = materials::Ground::new();
        let chunk = |east| {
            let geometry = mesher.geometry();
            mesher.dispatch(
                renderer,
                &geometry,
                east,
                if east { 0.5 } else { 1.8 },
                false,
            );
            let island = Mesh::new(geometry, ground.material(east));
            {
                let mut mesh = island.borrow_mut();
                mesh.cast_shadow = true;
                mesh.receive_shadow = true;
                mesh.visible = !east;
            }
            scene.add(&island);
            island
        };
        let west = chunk(false);
        let east = chunk(true);
        let (sea, clock, water_specular) = materials::water();
        scene.add(&sea);
        Self {
            scene,
            camera,
            mesher,
            west,
            east,
            clock,
            water_specular,
            ground,
        }
    }

    pub fn warm_up(&mut self, renderer: &mut Renderer) {
        let visible = [self.west.borrow().visible, self.east.borrow().visible];
        self.west.borrow_mut().visible = true;
        self.east.borrow_mut().visible = true;
        renderer.compile(&self.scene, &mut self.camera);
        self.west.borrow_mut().visible = visible[0];
        self.east.borrow_mut().visible = visible[1];
    }

    pub fn remesh(&self, renderer: &Renderer, uplift: f32) {
        self.mesher.dispatch(
            renderer,
            self.east.borrow().geometry().unwrap(),
            true,
            uplift,
            true,
        );
    }

    pub fn render(&mut self, renderer: &mut Renderer, seconds: f64) {
        self.clock.set(vec![seconds]);
        renderer.render(&self.scene, &mut self.camera);
    }
}
