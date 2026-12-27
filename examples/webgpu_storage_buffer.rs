//! Port of `three.js/examples/webgpu_storage_buffer.html`, calling the
//! three-rs API in the same order the page's `init()` / `stepAnimation()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the clock is pinned to zero.
//!
//! Four storage arrays of 32 elements, one `float`, one `vec2`, one `vec3` and
//! one `vec4`, hold `0 … 31`. Once a second a compute kernel reverses each in
//! place, and a unit plane shows them as four bands of 32 bars, reading an
//! element that is not the fragment's own.
//!
//! # Two canvases, one renderer
//!
//! The page calls `init()` twice, for a WebGPU backend on the left and a WebGL
//! one on the right, and is there to show `setPBO( true )`: on WebGL 2 a
//! storage array is read through a texture filled from a pixel buffer. The
//! port has no WebGL backend, so both halves run the WebGPU kernels and
//! material, each on its own buffers, as `examples/webgpu_texturegrad.rs`
//! does. `setPBO()` is ignored by three's WebGPU backend and has no
//! counterpart here.
//!
//! # The last bar
//!
//! The kernel is three's, race included. A workgroup is 64 lanes for 32
//! elements, and three leaves out the `instanceIndex >= count` return in a
//! kernel with a barrier, so lanes 32 to 63 read and write past the end. A
//! driver that clamps the index makes all of them write element 31. What the
//! last bar shows is then up to the driver: see
//! `docs/webgpu_storage_buffer-progress.md`.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::nodes::tsl::{
    block, float, if_then, instance_index, storage_f32, to_const, to_var, uint, uv, vec3,
    vec3_join, workgroup_barrier, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::utils::now_ms;
use three_rs::{
    plane_geometry, Color, Mesh, OrthographicCamera, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const size = 32;`
pub const SIZE: usize = 32;
/// `const barCount = 32;`
const BAR_COUNT: f64 = 32.0;

/// What one `init( forceWebGL )` call makes, and where its canvas sits on the
/// page.
pub struct Canvas {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    /// `arrayBufferNodes`: the `float`, `vec2`, `vec3` and `vec4` arrays.
    pub buffers: [StorageArray; 4],
    /// `const compute`: the reversal.
    compute: ComputeFlow,
    /// `forceWebGL`: the canvas styled `left: 50%`.
    pub force_webgl: bool,
}

pub struct App {
    pub renderer: Renderer,
    /// `init()` then `init( true )`.
    pub canvases: [Canvas; 2],
    width: f64,
    height: f64,
    /// When `setTimeout( stepAnimation, 1000 )` fires, on
    /// [`now_ms`]'s clock. `None` before the first step.
    next_step_ms: Option<f64>,
}

/// `storage( new StorageInstancedBufferAttribute( … ), type[ i ] )` for each
/// of the page's four types.
pub fn array_buffer_nodes() -> [StorageArray; 4] {
    [Type::F32, Type::Vec2, Type::Vec3, Type::Vec4]
        .map(|ty| storage_f32(&vec![0.0; SIZE * ty.components()], ty))
}

/// `computeInitOrder().compute( size )`.
pub fn compute_init(arrays: &[StorageArray; 4]) -> ComputeFlow {
    let statements = arrays
        .iter()
        .map(|array| array.element(instance_index()).assign(instance_index()))
        .collect();
    let mut flow = ComputeFlow::new(statements, SIZE);
    flow.name = Some("Buffer Order / Initialize".into());
    flow
}

/// `computeInvertOrder().compute( size )`.
pub fn compute_invert(arrays: &[StorageArray; 4]) -> ComputeFlow {
    let mut statements = Vec::new();
    for array in arrays {
        let invert_index = to_var(
            None,
            array.element(uint(SIZE as u32 - 1).sub(instance_index())),
        );
        statements.push(invert_index.clone());
        statements.push(workgroup_barrier());
        statements.push(array.element(instance_index()).assign(invert_index));
    }
    let mut flow = ComputeFlow::new(statements, SIZE);
    flow.name = Some("Buffer Order / Reverse".into());
    flow
}

/// `material.colorNode = Fn( () => { … } )()` — no layout, so three inlines
/// it into the fragment flow; `block` does the same here.
pub fn color_node(arrays: &[StorageArray; 4]) -> NodeRef {
    let size = || uint(SIZE as u32);

    // `const index = uint( uv().x.mul( size ).floor() ).toVar();`
    let index = to_var(None, uv().x().mul(SIZE as f64).floor().to_uint());
    // `const color = vec3( 0, 0, 0 ).toVar();`
    let color = to_var(None, vec3(0.0, 0.0, 0.0));

    let mut statements = vec![
        index.clone(),
        if_then(
            index.greater_than_equal(size()),
            vec![index.assign(size().sub(uint(1)))],
        ),
        color.clone(),
    ];

    for (band, array) in arrays.iter().enumerate() {
        let index_value = to_var(None, array.element(index.clone()));
        let value = index_value
            .to_float()
            .div(SIZE as f64)
            .mul(BAR_COUNT)
            .floor()
            .div(BAR_COUNT);
        let zero = || float(0.0);
        let rgb = match band {
            0 => vec![value, zero(), zero()],
            1 => vec![zero(), value, zero()],
            2 => vec![zero(), zero(), value],
            // Read three times, so three's builder promotes it to
            // `let nodeConst0` (`docs/nodes.md` §8, "Usage-promoted temps").
            _ => {
                let value = to_const(None, value);
                vec![value.clone(), value.clone(), value]
            }
        };
        statements.push(if_then(
            uv().y().greater_than(band as f64 * 0.25),
            vec![index_value, color.assign(vec3_join(rgb))],
        ));
    }

    block(statements, color)
}

/// One `init( forceWebGL )`, up to `renderer.compute( computeInit )`.
fn init_canvas(renderer: &mut Renderer, force_webgl: bool) -> Canvas {
    let aspect = (INNER_WIDTH / 2.0) / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
    camera.object.position.z = 1.0;

    let mut scene = Scene::new();

    // texture

    let buffers = array_buffer_nodes();

    // compute

    let compute_init = compute_init(&buffers);
    let compute = compute_invert(&buffers);

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x00ff00);
    material.color_node = Some(color_node(&buffers));

    let plane = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    scene.add(&plane);

    scene.set_background(Color::from_hex(if force_webgl {
        0x212121
    } else {
        0x313131
    }));

    renderer.compute(&compute_init).unwrap();

    Canvas {
        scene,
        camera,
        buffers,
        compute,
        force_webgl,
    }
}

pub fn init() -> App {
    // `new THREE.WebGPURenderer( { antialias: false } )`, sized to the whole
    // window rather than to half of it: see the module docs.
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let canvases = [
        init_canvas(&mut renderer, false),
        init_canvas(&mut renderer, true),
    ];

    renderer.info_mut().auto_reset = false;

    App {
        renderer,
        canvases,
        width: INNER_WIDTH,
        height: INNER_HEIGHT,
        next_step_ms: None,
    }
}

/// Both canvases' `stepAnimation()`. The page draws only when it steps, once
/// a second, and leaves the canvas alone in between; a host that asks for a
/// frame sooner gets the last step drawn again, with no reversal. The pass
/// timings the page prints over the canvases are not ported.
pub fn animate(app: &mut App) {
    app.renderer.info_mut().reset();

    if app.next_step_ms.is_none_or(|next| now_ms() >= next) {
        for canvas in &app.canvases {
            app.renderer.compute(&canvas.compute).unwrap();
        }
        app.next_step_ms = Some(now_ms() + 1000.0);
    }

    let half = app.width / 2.0;
    app.renderer.set_scissor_test(true);
    for canvas in &mut app.canvases {
        let left = if canvas.force_webgl { half } else { 0.0 };
        app.renderer.set_viewport(left, 0.0, half, app.height);
        app.renderer.set_scissor(left, 0.0, half, app.height);
        app.renderer.render(&canvas.scene, &mut canvas.camera);
    }
    app.renderer.set_scissor_test(false);
}

/// The page's `onWindowResize()`, once per canvas: each keeps its frustum
/// height and takes half the window's aspect.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.width = width;
    app.height = height;
    app.renderer.set_size(width, height);

    let aspect = (width / 2.0) / height;
    for canvas in &mut app.canvases {
        let camera = &mut canvas.camera;
        let frustum_height = camera.top - camera.bottom;
        camera.left = -frustum_height * aspect / 2.0;
        camera.right = frustum_height * aspect / 2.0;
        camera.update_projection_matrix();
    }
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
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // compares no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_storage_buffer.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
