use std::rc::Rc;
use three_rs::addons::controls::OrbitControls;
use three_rs::addons::renderers::{Css2DLabel, Css2DObject, Css2DRenderer};
use three_rs::core::BufferAttribute;
use three_rs::geometries::{cylinder_geometry, edges_geometry_default, wireframe_geometry};
use three_rs::{
    box_geometry, sphere_geometry, AmbientLight, Background, BufferGeometry, Color,
    DirectionalLight, GridHelper, InstancedMesh, LineBasicNodeMaterial, LineSegments, Matrix4,
    Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera,
    Quaternion, Raycaster, Renderer, Scene, Vector2, Vector3,
};

const UP: Vector3 = Vector3::new(0.0, 1.0, 0.0);
const WHITE: Color = Color::new(1.0, 1.0, 1.0);
const RADIUS: f64 = 2.0;

struct Mark {
    base: Vector3,
    axis: Vector3,
    height: f64,
}

impl Mark {
    fn point(&self, distance: f64) -> Vector3 {
        let mut point = self.base;
        point.add_scaled_vector(&self.axis, distance);
        point
    }
}

pub struct App {
    scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    labels: Css2DRenderer,
    label: ObjectRef,
    leader: ObjectRef,
    instances: ObjectRef,
    marks: Vec<Mark>,
    globe: Option<ObjectRef>,
    outline: Option<ObjectRef>,
    selected: Option<usize>,
    phase: f64,
}

fn lines(geometry: BufferGeometry, color: u32) -> ObjectRef {
    LineSegments::new(
        Rc::new(geometry),
        LineBasicNodeMaterial::line(Color::from_hex(color)),
    )
}

pub fn city() -> App {
    const SIDE: usize = 9;
    const BLOCK: f64 = 0.74;
    let mut marks = Vec::new();
    for row in 0..SIDE {
        for col in 0..SIDE {
            let x = col as f64 - (SIDE / 2) as f64;
            let z = row as f64 - (SIDE / 2) as f64;
            let wave = (x * 2.3 + z * 1.7).cos();
            marks.push(Mark {
                base: Vector3::new(x, 0.0, z),
                axis: UP,
                height: 0.45 + (3.4 + wave) / (1.0 + 0.18 * (x * x + z * z)),
            });
        }
    }
    let block = box_geometry(BLOCK, 1.0, BLOCK, 1, 1, 1);
    let outline = lines(edges_geometry_default(&block), 0xfff3c2);
    let mut app = App::new(block, marks, Vector3::new(9.0, 10.0, 13.0));
    app.scene.add(&GridHelper::new(
        SIDE as f64,
        SIDE,
        Color::from_hex(0x47758b),
        Color::from_hex(0x294861),
    ));
    app.scene.add(&outline);
    app.outline = Some(outline);
    app.select(Some(SIDE * SIDE / 2));
    app
}

pub fn planet() -> App {
    const SAMPLES: usize = 220;
    const PIN: f64 = 0.066;
    let golden_angle = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    let mut marks = Vec::new();
    for i in 0..SAMPLES {
        let y = 1.0 - 2.0 * (i as f64 + 0.5) / SAMPLES as f64;
        let ring = (1.0 - y * y).sqrt();
        let angle = i as f64 * golden_angle;
        let axis = Vector3::new(ring * angle.sin(), y, ring * angle.cos());
        let mut base = axis;
        base.multiply_scalar(RADIUS);
        marks.push(Mark {
            base,
            axis,
            height: 0.2 + 0.65 * (angle * 1.3).sin().abs(),
        });
    }
    let mut app = App::new(
        cylinder_geometry(PIN, PIN, 1.0, 12),
        marks,
        Vector3::new(0.0, 0.0, 9.0),
    );
    let mut ocean = MeshBasicNodeMaterial::new();
    ocean.color = Color::from_hex(0x11314d);
    let globe = Mesh::new(Rc::new(sphere_geometry(RADIUS, 64, 32)), ocean);
    app.scene.add(&globe);
    app.globe = Some(globe);
    // Lift the coarse wireframe above the smooth surface.
    let shell = sphere_geometry(RADIUS + 0.03, 32, 16);
    app.scene.add(&lines(wireframe_geometry(&shell), 0x286080));
    app.controls.auto_rotate = true;
    let north = app.marks.iter().position(|m| m.axis.z > 0.5).unwrap();
    app.select(Some(north));
    app
}

impl App {
    fn new(geometry: BufferGeometry, marks: Vec<Mark>, eye: Vector3) -> Self {
        let mut scene = Scene::new();
        scene.background = Some(Background::Color(Color::from_hex(0x081424)));
        scene.add(&AmbientLight::new(WHITE, 1.6));
        let sun = DirectionalLight::new(WHITE, 3.0);
        sun.borrow_mut().position.set(-3.0, 6.0, 4.0);
        scene.add(&sun);
        let mut camera = PerspectiveCamera::new(45.0, 1.0, 0.1, 100.0);
        camera.node.borrow_mut().position = eye;
        let controls = OrbitControls::new(&mut camera);
        let material = MeshStandardNodeMaterial::standard(WHITE, 0.7, 0.0);
        let instances = InstancedMesh::new(Rc::new(geometry), material, marks.len());
        scene.add(&instances);
        let label = Css2DObject::new();
        let mut segment = BufferGeometry::new();
        segment.set_attribute("position", BufferAttribute::new(vec![0.0; 6], 3));
        let leader = lines(segment, 0xffcd78);
        scene.add(&leader).add(&label);
        Self {
            scene,
            camera,
            controls,
            labels: Css2DRenderer::new(),
            label,
            leader,
            instances,
            marks,
            globe: None,
            outline: None,
            selected: None,
            phase: 0.0,
        }
    }

    /// Release scene handles before the renderer sweeps its upload caches.
    pub fn dispose(self, renderer: &mut Renderer) {
        self.scene.node.clear();
        let mut camera = self.camera;
        drop((self.instances, self.globe, self.outline, self.leader));
        renderer.render(&self.scene, &mut camera);
    }

    pub fn resize(&mut self, renderer: &mut Renderer, width: f64, height: f64) {
        self.camera.aspect = width / height;
        self.camera.update_projection_matrix();
        self.controls.set_element_size(width, height);
        self.labels.set_size(width, height);
        renderer.set_size(width, height);
    }

    pub fn update(&mut self, phase: f64) {
        self.phase = phase;
        let mut node = self.instances.borrow_mut();
        for (i, mark) in self.marks.iter().enumerate() {
            let height = self.height(i, phase);
            let mut rotation = Quaternion::default();
            rotation.set_from_unit_vectors(&UP, &mark.axis);
            let mut matrix = Matrix4::identity();
            matrix.compose(
                &mark.point(height / 2.0),
                &rotation,
                &Vector3::new(1.0, height, 1.0),
            );
            node.set_matrix_at(i, &matrix);
            let color = if self.selected == Some(i) {
                0xffad42
            } else if i % 3 == 0 {
                0x61e4ce
            } else {
                0x429bf5
            };
            node.set_color_at(i, &Color::from_hex(color));
            if self.selected == Some(i) {
                self.annotate(mark, height);
            }
        }
        node.payload
            .instanced_mesh_mut()
            .unwrap()
            .compute_bounding_sphere();
    }

    fn height(&self, i: usize, phase: f64) -> f64 {
        self.marks[i].height * (1.0 + 0.32 * (phase + i as f64).sin())
    }

    fn annotate(&self, mark: &Mark, height: f64) {
        if let Some(outline) = &self.outline {
            let mut edge = outline.borrow_mut();
            edge.position = mark.point(height / 2.0);
            edge.scale.y = height;
        }
        let tip = mark.point(height);
        let anchor = mark.point(height + 0.55);
        self.label.borrow_mut().position = anchor;
        let node = self.leader.borrow();
        let position = node.geometry().unwrap().get_attribute("position").unwrap();
        position.array_mut().copy_from_slice(&[
            tip.x as f32,
            tip.y as f32,
            tip.z as f32,
            anchor.x as f32,
            anchor.y as f32,
            anchor.z as f32,
        ]);
        position.set_needs_update();
    }

    pub fn select(&mut self, item: Option<usize>) {
        self.selected = item;
        for node in [&self.label, &self.leader].into_iter().chain(&self.outline) {
            node.borrow_mut().visible = item.is_some();
        }
        if let Some(i) = item {
            self.label.borrow_mut().name = format!("SITE {i}");
        }
        self.update(self.phase);
    }

    /// Call after rendering, with pointer coordinates in normalized device space.
    pub fn pick(&self, pointer: Vector2) -> Option<usize> {
        let mut ray = Raycaster::default();
        ray.set_from_camera(&pointer, &self.camera);
        let mut targets = vec![self.instances.clone()];
        targets.extend(self.globe.iter().cloned());
        ray.intersect_objects(&targets, false).first()?.instance_id
    }

    pub fn render(&mut self, renderer: &mut Renderer, delta: f64) -> Vec<Css2DLabel> {
        self.controls.update(&mut self.camera, Some(delta));
        if let (Some(i), Some(_)) = (self.selected, &self.globe) {
            let eye = self.camera.node.borrow().position;
            let visible = self.marks[i].axis.dot(&eye) > RADIUS;
            self.label.borrow_mut().visible = visible;
            self.leader.borrow_mut().visible = visible;
        }
        renderer.render(&self.scene, &mut self.camera);
        self.labels.render(&self.scene, &mut self.camera)
    }
}
