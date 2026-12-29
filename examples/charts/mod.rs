//! Shared frame for the two headless chart examples. World units are grid cells.
use std::rc::Rc;
use three_rs::addons::controls::OrbitControls;
use three_rs::addons::renderers::{Css2DObject, Css2DRenderer};
use three_rs::{
    BufferGeometry, Color, Intersection, LineSegments, MeshBasicNodeMaterial, ObjectRef,
    OrthographicCamera, PerspectiveCamera, Raycaster, Renderer, RendererParameters, Scene, Vector2,
    Vector3,
};

pub mod bars;
pub mod surface;

const SIZE: usize = 8;
const HALF: f64 = SIZE as f64 / 2.0;
const WIDTH: f64 = 800.0;
const HEIGHT: f64 = 500.0;

pub struct Chart {
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub data: ObjectRef,
    labels: Css2DRenderer,
    top: Option<OrthographicCamera>,
}

impl Chart {
    fn new(data: ObjectRef) -> Self {
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0x101928));
        scene.add(&data);
        let mut grid = Vec::new();
        for i in 0..=SIZE {
            let t = i as f64 - HALF;
            grid.extend([
                Vector3::new(t, 0., -HALF),
                Vector3::new(t, 0., HALF),
                Vector3::new(-HALF, 0., t),
                Vector3::new(HALF, 0., t),
            ]);
            if i % 2 == 0 {
                let margin = HALF + 0.38;
                for position in [Vector3::new(t, 0., margin), Vector3::new(margin, 0., t)] {
                    let label = Css2DObject::new();
                    label.borrow_mut().name = i.to_string();
                    label.borrow_mut().position = position;
                    scene.add(&label);
                }
            }
        }
        let mut geometry = BufferGeometry::new();
        geometry.set_from_points(&grid);
        scene.add(&LineSegments::new(
            Rc::new(geometry),
            MeshBasicNodeMaterial::line(Color::from_hex(0x526983)),
        ));
        let mut labels = Css2DRenderer::new();
        labels.set_size(WIDTH, HEIGHT);
        let mut camera = PerspectiveCamera::new(38., WIDTH / HEIGHT, 0.1, 100.);
        camera.node.borrow_mut().position.set(0., 11., 14.);
        let mut controls = OrbitControls::new(&mut camera);
        controls.set_element_size(WIDTH, HEIGHT);
        controls.rotate_left(&mut camera, -0.65);
        camera.update_matrix_world();
        Self {
            scene,
            camera,
            controls,
            data,
            labels,
            top: None,
        }
    }

    /// Snap to a plan view without losing the orbit camera's pose.
    pub fn snap_top(&mut self) {
        let half_height = HALF + 1.;
        let half_width = half_height * WIDTH / HEIGHT;
        let mut camera = OrthographicCamera::new(
            -half_width,
            half_width,
            half_height,
            -half_height,
            0.1,
            100.,
        );
        camera.node.borrow_mut().position.y = 10.;
        camera.node.borrow_mut().up.set(0., 0., -1.);
        camera.look_at(&Vector3::ZERO);
        camera.update_matrix_world();
        self.top = Some(camera);
    }

    pub fn pick(&self, pointer: Vector2) -> Option<Intersection> {
        let mut ray = Raycaster::default();
        if let Some(top) = &self.top {
            ray.set_from_camera(&pointer, top);
        } else {
            ray.set_from_camera(&pointer, &self.camera);
        }
        ray.intersect_object(&self.data, false).into_iter().next()
    }

    pub fn frame(&mut self, renderer: &mut Renderer) -> Vec<u8> {
        let labels = if let Some(top) = &mut self.top {
            renderer.render(&self.scene, &mut *top);
            self.labels.render(&self.scene, top)
        } else {
            self.controls.update(&mut self.camera, None);
            renderer.render(&self.scene, &mut self.camera);
            self.labels.render(&self.scene, &mut self.camera)
        };
        let (width, height, mut pixels) = renderer.read_canvas_pixels().unwrap();
        for label in labels {
            if label.visible {
                let origin = label.top_left(6., 10.);
                draw_tick(
                    &mut pixels,
                    width,
                    height,
                    origin,
                    &label.object.borrow().name,
                );
            }
        }
        pixels
    }

    pub fn dispose(self) {
        self.scene.node.clear();
    }
}

// A native PNG has no DOM. Paint the even axis ticks at their CSS2D positions.
fn draw_tick(pixels: &mut [u8], width: u32, height: u32, origin: Vector2, text: &str) {
    let rows = match text {
        "0" => [7, 5, 5, 5, 7],
        "2" => [7, 1, 7, 4, 7],
        "4" => [5, 5, 7, 1, 1],
        "6" => [7, 4, 7, 5, 7],
        "8" => [7, 5, 7, 5, 7],
        _ => unreachable!(),
    };
    for y in 0..10 {
        for x in 0..6 {
            if rows[y / 2] & (4 >> (x / 2)) == 0 {
                continue;
            }
            let px = origin.x.round() as i32 + x;
            let py = origin.y.round() as i32 + y as i32;
            if (0..width as i32).contains(&px) && (0..height as i32).contains(&py) {
                let offset = (py as usize * width as usize + px as usize) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[209, 226, 248, 255]);
            }
        }
    }
}

pub fn renderer() -> Renderer {
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_size(WIDTH, HEIGHT);
    renderer
}

pub fn save(mut chart: Chart, default_path: &str) {
    let mut renderer = renderer();
    println!("adapter: {:?}", renderer.adapter_info());
    let mut path = default_path.to_owned();
    for argument in std::env::args().skip(1) {
        if argument == "--top" {
            chart.snap_top();
        } else {
            path = argument;
        }
    }
    let pixels = chart.frame(&mut renderer);
    if let Some(hit) = chart.pick(Vector2::ZERO) {
        println!(
            "center hit at {:?}, instance {:?}",
            hit.point, hit.instance_id
        );
    }
    three_rs::testing::write_png(&path, WIDTH as u32, HEIGHT as u32, &pixels);
    println!("wrote {path}");
    chart.dispose();
}
