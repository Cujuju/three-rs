//! Port of `three.js/examples/webgpu_compute_geometry.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! A head whose vertices are springs. `Jelly / Update`, the material's
//! `geometryNode`, pulls the vertices near the pointer towards it, pulls every
//! vertex back to where the model has it, and damps the speed that builds up.
//! It writes the geometry's `storagePosition` attribute, which the material's
//! `positionNode` reads.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor` and there is no pointer, so the graded frame is the head
//! at rest after one step. What the step does with a pointer is checked in
//! `tests/renderer_compute_geometry.rs`.
//!
//! The `Inspector` panel and its four sliders are hidden by `clean-page.js`
//! and are not ported; their uniforms are on [`Jelly`].

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{ArrayKind, StorageBufferAttribute};
use three_rs::loaders::GltfLoader;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    attribute, color, distance, float, if_then, instance_index, object_world_matrix, screen_uv,
    storage, storage_f32, uniform_settable, vec4_join, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::{
    Background, MeshNormalNodeMaterial, ObjectRef, PerspectiveCamera, Raycaster, Renderer,
    RendererParameters, Scene, Vector2,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// The page's module-level uniforms, and the `jelly` `Fn` over them.
pub struct Jelly {
    /// `uniform( vec4( 0 ) )` — where the pointer meets the mesh; `w` is 1
    /// while it does.
    pub pointer_position: SettableValue,
    /// How strong the spring is.
    pub elasticity: SettableValue,
    /// Damping factor (energy loss).
    pub damping: SettableValue,
    pub brush_size: SettableValue,
    pub brush_strength: SettableValue,
    pointer_position_node: NodeRef,
    elasticity_node: NodeRef,
    damping_node: NodeRef,
    brush_size_node: NodeRef,
    brush_strength_node: NodeRef,
}

/// What [`Jelly::kernels`] makes for one mesh.
pub struct JellyKernels {
    /// `'Jelly / Update'`, with `'Jelly / Initialize'` as its `onInit`.
    pub update: ComputeFlow,
    /// The `storagePosition` attribute's buffer.
    pub positions: StorageArray,
    /// `speedAttribute`.
    pub speeds: StorageArray,
}

impl Default for Jelly {
    fn default() -> Self {
        let scalar = |value| uniform_settable(Type::F32, vec![value]);
        let (pointer_position_node, pointer_position) = uniform_settable(Type::Vec4, vec![0.0; 4]);
        let (elasticity_node, elasticity) = scalar(0.4);
        let (damping_node, damping) = scalar(0.94);
        let (brush_size_node, brush_size) = scalar(0.25);
        let (brush_strength_node, brush_strength) = scalar(0.22);
        Self {
            pointer_position,
            elasticity,
            damping,
            brush_size,
            brush_strength,
            pointer_position_node,
            elasticity_node,
            damping_node,
            brush_size_node,
            brush_strength_node,
        }
    }
}

impl Jelly {
    /// The page's `jelly` `Fn`, given its builder's `geometry` and `object` by
    /// way of the mesh: gives the geometry a `storagePosition` attribute and
    /// returns the kernel that writes it.
    pub fn kernels(&self, object: &ObjectRef) -> JellyKernels {
        let mut geometry = (**object.borrow().geometry().expect("a mesh")).clone();

        // Create storage buffer attribute for modified position.
        let position_base = geometry.position().expect("positions").array().to_vec();
        let count = position_base.len() / 3;
        let position_storage = StorageBufferAttribute::new(count, 3, ArrayKind::F32);
        let speed_buffer = StorageBufferAttribute::new(count, 3, ArrayKind::F32);
        geometry.set_attribute("storagePosition", position_storage.clone().into());
        object.borrow_mut().mesh_mut().expect("a mesh").geometry = Rc::new(geometry);

        // Attributes
        let positions_base = storage_f32(&position_base, Type::Vec3);
        let positions = storage(&position_storage, Type::Vec3, count);
        let speeds = storage(&speed_buffer, Type::Vec3, count);

        // Base vec3 position of the mesh vertices.
        let base_position = positions_base.element(instance_index());
        // Mesh vertices after compute modification.
        let current_position = positions.element(instance_index());
        // Speed of each mesh vertex.
        let current_speed = speeds.element(instance_index());

        // Modified storage position starts out the same as the base position.
        let mut init = ComputeFlow::new(vec![current_position.assign(&base_position)], count);
        init.name = Some("Jelly / Initialize".to_string());

        // pinch
        let pointer = &self.pointer_position_node;
        let pinch = {
            // `objectWorldMatrix( object ).mul( currentPosition )` is a `vec4`,
            // so everything it meets below becomes one, with a `w` of 1.
            let point = |v: NodeRef| vec4_join(vec![v, float(1.0)]);
            let world_position = object_world_matrix(object).mul(point(current_position.clone()));

            let dist = distance(&world_position, point(pointer.xyz()));
            let direction = point(pointer.xyz()).sub(&world_position).normalize();

            let power = self
                .brush_size_node
                .sub(dist)
                .max(0.0)
                .mul(&self.brush_strength_node);

            current_position.assign(
                point(current_position.clone())
                    .add(direction.mul(power))
                    .xyz(),
            )
        };

        // compute ( jelly )
        let displacement = distance(&base_position, &current_position);
        let force = self
            .elasticity_node
            .mul(displacement)
            .mul(base_position.sub(&current_position));

        let mut update = ComputeFlow::new(
            vec![
                if_then(pointer.w().equal(1.0), vec![pinch]),
                current_speed.add_assign(force),
                current_speed.mul_assign(&self.damping_node),
                current_position.add_assign(&current_speed),
            ],
            count,
        );
        update.name = Some("Jelly / Update".to_string());
        // initialize the storage buffer with the base position
        update.on_init = Some(Box::new(init));

        JellyKernels {
            update,
            positions,
            speeds,
        }
    }
}

/// The jelly effect material, given to `mesh`.
pub fn apply_material(jelly: &Jelly, mesh: &ObjectRef) {
    let mut material = MeshNormalNodeMaterial::normal();
    material.geometry_node = Some(jelly.kernels(mesh).update.into());
    material.position_node = Some(attribute("storagePosition", Type::Vec3));
    mesh.borrow_mut().mesh_mut().expect("a mesh").material = Some(material);
}

/// `scene.backgroundNode`.
pub fn background_node() -> NodeRef {
    let bg_color = screen_uv().y().mix(color(0x9f87f7), color(0xf2cdcd));
    let bg_vignette = distance(screen_uv(), 0.5)
        .remap_clamp(0.3, 0.8, 0.0, 1.0)
        .one_minus();
    let bg_intensity = 4.0;
    bg_color.mul(bg_vignette.mul(color(0xa78ff6).mul(bg_intensity)))
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub jelly: Jelly,
    pub mesh: ObjectRef,
    pointer: Vector2,
    raycaster: Raycaster,
}

/// The page's `init()`, and its `GLTFLoader` callback, which the harness waits
/// for before it takes its frame.
pub fn init() -> App {
    let jelly = Jelly::default();

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 1.0;

    let mut scene = Scene::new();

    let raycaster = Raycaster::default();
    let pointer = Vector2::ZERO;

    // background
    scene.background = Some(Background::Node(background_node()));

    // model
    let path = three_rs::testing::three_js_dir()
        .join("examples/models/gltf/LeePerrySmith/LeePerrySmith.glb");
    let gltf = GltfLoader::load(path).expect("LeePerrySmith.glb");
    let mesh = gltf.scene.children()[0].clone();
    mesh.borrow_mut().scale.set_scalar(0.1);
    apply_material(&jelly, &mesh);
    scene.add(&mesh);

    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 0.7;
    controls.max_distance = 2.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        jelly,
        mesh,
        pointer,
        raycaster,
    }
}

/// The page's `onPointerMove( event )`, `x` and `y` being its `clientX` and
/// `clientY`.
pub fn on_pointer_move(app: &mut App, x: f64, y: f64) {
    let (width, height) = app.renderer.size();
    app.pointer = Vector2::new((x / width) * 2.0 - 1.0, 1.0 - (y / height) * 2.0);

    app.raycaster.set_from_camera(&app.pointer, &app.camera);

    let intersects = app.raycaster.intersect_object(&app.scene.node, true);

    let pointer_position = &app.jelly.pointer_position;
    if let Some(intersect) = intersects.first() {
        let point = intersect.point;
        pointer_position.set(vec![point.x, point.y, point.z, 1.0]); // enable
    } else {
        let mut value = pointer_position.get();
        value[3] = 0.0; // disable
        pointer_position.set(value);
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
    app.controls.set_element_size(width, height);
}

pub fn animate(app: &mut App) {
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_geometry.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
