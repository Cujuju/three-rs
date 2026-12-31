mod skin;
mod troupe;
pub use troupe::Troupe;

use std::rc::Rc;
use three_rs::loaders::Ktx2Loader;
use three_rs::{
    plane_geometry, AmbientLight, Color, DirectionalLight, Mesh, MeshStandardNodeMaterial,
    OrthographicCamera, Renderer, Scene,
};

pub const SIDE: usize = 4;
pub const CELL_WIDTH: f64 = 3.2;
pub const CELL_HEIGHT: f64 = 2.4;
const HALF_WIDTH: f64 = SIDE as f64 * CELL_WIDTH / 2.0;
const HALF_HEIGHT: f64 = SIDE as f64 * CELL_HEIGHT / 2.0;
const WHITE: Color = Color::new(1.0, 1.0, 1.0);

pub struct App {
    scene: Scene,
    camera: OrthographicCamera,
    pub groups: [Troupe; 2],
}

impl App {
    pub fn new(loader: &Ktx2Loader) -> Self {
        let scene = Scene::new();
        scene.add(&AmbientLight::new(WHITE, 0.6));
        let sun = DirectionalLight::new(WHITE, 3.0);
        {
            let mut light = sun.borrow_mut();
            light.position.set(-7.0, 4.0, 10.0);
            light.cast_shadow = true;
            let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
            let radius = HALF_WIDTH.hypot(HALF_HEIGHT);
            shadow.camera.set_bounds(-radius, radius, radius, -radius);
            shadow.camera.set_far(30.0);
        }
        scene.add(&sun);
        let wall = Mesh::new(
            Rc::new(plane_geometry(HALF_WIDTH * 2.0, HALF_HEIGHT * 2.0, 1, 1)),
            MeshStandardNodeMaterial::standard(Color::from_hex(0x83b6cc), 1.0, 0.0),
        );
        wall.borrow_mut().position.z = -1.0;
        wall.borrow_mut().receive_shadow = true;
        scene.add(&wall);
        let groups = [
            Troupe::load(include_bytes!("antenna.gltf"), loader, 0),
            Troupe::load(include_bytes!("ears.gltf"), loader, 1),
        ];
        for group in &groups {
            for mesh in &group.meshes {
                scene.add(mesh);
            }
        }
        let camera = OrthographicCamera::new(
            -HALF_WIDTH,
            HALF_WIDTH,
            HALF_HEIGHT,
            -HALF_HEIGHT,
            0.1,
            20.0,
        );
        camera.node.borrow_mut().position.z = 5.0;
        let mut app = Self {
            scene,
            camera,
            groups,
        };
        app.update(0.0);
        app
    }

    pub fn resize(&mut self, renderer: &mut Renderer, width: f64, height: f64) {
        let aspect = width / height;
        self.camera.right = HALF_WIDTH.max(HALF_HEIGHT * aspect);
        self.camera.left = -self.camera.right;
        self.camera.top = self.camera.right / aspect;
        self.camera.bottom = -self.camera.top;
        self.camera.update_projection_matrix();
        renderer.set_size(width, height);
    }

    pub fn update(&mut self, phase: f64) {
        use std::f64::consts::{FRAC_PI_3, TAU};
        for (group, troupe) in self.groups.iter_mut().enumerate() {
            for layer in 0..troupe.count() {
                // An odd period avoids mirrored sine samples at phase zero.
                let offset = (layer * 2 + group) as f64 / (SIDE * SIDE + 1) as f64;
                let angle = FRAC_PI_3 * (phase + TAU * offset).sin();
                troupe.pose(layer, angle, -angle / 2.0);
            }
        }
    }

    pub fn render(&mut self, renderer: &mut Renderer) {
        renderer.shadow_map_enabled = true;
        renderer.render(&self.scene, &mut self.camera);
    }
}
