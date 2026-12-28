//! Port of `three.js/examples/webgpu_compute_texture_pingpong.html` at r188,
//! calling the three-rs API in the same order the page's `init()` /
//! `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Two 512² half-float `StorageTexture`s. One kernel fills the first with a
//! hash noise, once a second; another blurs one into the other every frame,
//! in alternating directions, and the plane shows the one just written. Each
//! direction is its own `ComputeNode`, because a storage binding's access is
//! part of the layout: a texture is `read` in one and `write` in the other.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    float, instance_index, int, ivec2, join, storage_texture, texture_store, to_const, uint,
    uniform_settable, vec2, vec2_join, vec4_join, StorageTextureNode,
};
use three_rs::nodes::{ComputeFlow, NodeRef, StorageAccess, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PerspectiveCamera, Renderer, RendererParameters, Scene, Texture, TextureType,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const width = 512, height = 512;`
pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 512;

/// `rand2`: the shadertoy hash. Its low bits are the GPU's `sin()`, scaled by
/// 43758, which is why the frame differs from one GPU to the next.
fn rand2(n: NodeRef) -> NodeRef {
    n.dot(vec2(12.9898, 4.1414)).sin().mul(43758.5453).fract()
}

/// `computeInit().compute( width * height )`, writing `ping`.
///
/// The kernels are functions of their own so `tests/nodes_texture_wgsl.rs`
/// builds exactly what the example runs. The `to_const`s are the temporaries
/// three promotes to a `let` because they are read more than once.
pub fn compute_init(ping: &Texture, seed: &NodeRef) -> ComputeFlow {
    let write_ping = storage_texture(ping).set_access(StorageAccess::WriteOnly);

    let pos_x = to_const(None, instance_index().modulo(uint(WIDTH)));
    let pos_y = to_const(None, instance_index().div(uint(WIDTH)));
    let index_uv = join(Type::UVec2, vec![pos_x.clone(), pos_y.clone()]);
    let uv = to_const(
        None,
        vec2_join(vec![
            pos_x.to(Type::F32).div(f64::from(WIDTH)),
            pos_y.to(Type::F32).div(f64::from(HEIGHT)),
        ]),
    );

    let rand = |scale: f64| rand2(uv.add(seed.mul(scale)));
    let r = rand(100.0).sub(rand(300.0));
    let g = rand(200.0).sub(rand(300.0));
    let b = rand(200.0).sub(rand(100.0));

    let store = texture_store(&write_ping, index_uv, vec4_join(vec![r, g, b, float(1.0)]));

    let mut kernel = ComputeFlow::new(vec![store], (WIDTH * HEIGHT) as usize);
    kernel.name = Some("Ping-Pong Texture / Initialize".into());
    kernel
}

/// `blur( readTex, uv )`: the mean of the texel and its four diagonal
/// neighbours, through `.load()`. A load outside the texture is zero, so the
/// border darkens frame by frame.
fn blur(read_tex: &StorageTextureNode, uv: &NodeRef) -> NodeRef {
    let load = |x: i64, y: i64| read_tex.load(uv.add(ivec2(int(x), int(y))));

    let c0 = load(-1, 1);
    let c1 = load(-1, -1);
    let c2 = load(0, 0);
    let c3 = load(1, -1);
    let c4 = load(1, 1);

    c0.add(c1).add(c2).add(c3).add(c4).div(5.0)
}

/// `computePingPong( readTex, writeTex ).compute( width * height )`.
pub fn compute_ping_pong(read: &Texture, write: &Texture, name: &str) -> ComputeFlow {
    let read_tex = storage_texture(read).set_access(StorageAccess::ReadOnly);
    let write_tex = storage_texture(write).set_access(StorageAccess::WriteOnly);

    let pos_x = instance_index().modulo(uint(WIDTH));
    let pos_y = instance_index().div(uint(WIDTH));
    let index_uv = to_const(None, ivec2(pos_x.to(Type::I32), pos_y.to(Type::I32)));

    let color = blur(&read_tex, &index_uv);

    let store = texture_store(
        &write_tex,
        index_uv,
        vec4_join(vec![color.rgb().mul(1.05), float(1.0)]),
    );

    let mut kernel = ComputeFlow::new(vec![store], (WIDTH * HEIGHT) as usize);
    kernel.name = Some(name.into());
    kernel
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub plane: ObjectRef,
    pub ping_texture: Texture,
    pub pong_texture: Texture,
    pub compute_init_node: ComputeFlow,
    pub compute_to_ping: ComputeFlow,
    pub compute_to_pong: ComputeFlow,
    pub seed: SettableValue,
    /// The page's `Math.random`, as the e2e harness replaces it.
    random: DeterministicRandom,
    pub phase: bool,
    last_update: i64,
}

pub fn init() -> App {
    let aspect = INNER_WIDTH / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
    camera.object.position.z = 1.0;
    camera.update_matrix_world();

    let scene = Scene::new();

    // `const seed = uniform( new THREE.Vector2() );`
    let (seed_node, seed) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);

    // texture

    let ping_texture = Texture::storage(WIDTH, HEIGHT);
    let pong_texture = Texture::storage(WIDTH, HEIGHT);

    // `const hdr = true;`
    ping_texture.set_texture_type(TextureType::HalfFloat);
    pong_texture.set_texture_type(TextureType::HalfFloat);

    let compute_init_node = compute_init(&ping_texture, &seed_node);

    let compute_to_pong = compute_ping_pong(
        &ping_texture,
        &pong_texture,
        "Ping-Pong Texture / Update, Ping to Pong",
    );
    let compute_to_ping = compute_ping_pong(
        &pong_texture,
        &ping_texture,
        "Ping-Pong Texture / Update, Pong to Ping",
    );

    //

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xffffff);
    material.map = Some(pong_texture.clone());

    let plane = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    scene.add(&plane);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // compute init

    renderer.compute(&compute_init_node).unwrap();

    App {
        renderer,
        scene,
        camera,
        plane,
        ping_texture,
        pong_texture,
        compute_init_node,
        compute_to_ping,
        compute_to_pong,
        seed,
        random: DeterministicRandom::new(),
        phase: true,
        last_update: -1,
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    // `Math.floor( performance.now() / 1000 )`
    let seconds = (three_rs::utils::now_ms() / 1000.0).floor() as i64;

    // reset every second

    if app.phase && seconds != app.last_update {
        app.seed.set(vec![app.random.next(), app.random.next()]);

        app.renderer.compute(&app.compute_init_node).unwrap();

        app.last_update = seconds;
    }

    // compute step

    let (step, map) = if app.phase {
        (&app.compute_to_pong, &app.pong_texture)
    } else {
        (&app.compute_to_ping, &app.ping_texture)
    };
    app.renderer.compute(step).unwrap();

    // `material.map = phase ? pongTexture : pingTexture;`
    if let Some(material) = app
        .plane
        .borrow_mut()
        .mesh_mut()
        .and_then(|mesh| mesh.material.as_mut())
    {
        material.map = Some(map.clone());
    }

    app.phase = !app.phase;

    // render step

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`: the frustum keeps its height of 2 and
/// widens to the new aspect.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);

    let aspect = width / height;
    let frustum_height = app.camera.top - app.camera.bottom;
    app.camera.left = -frustum_height * aspect / 2.0;
    app.camera.right = frustum_height * aspect / 2.0;
    app.camera.update_projection_matrix();
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_texture_pingpong.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
