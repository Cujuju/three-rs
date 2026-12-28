//! Port of `examples/webgpu_compute_prefix_sum.html` at r188: the running sum
//! of 16384 ones, and then a second later ones again, for ever.
//!
//! `elements[ i ]` starts as one and becomes the sum of the elements before
//! it, which is `i`. A plane shows them in rows of 128 from its bottom left,
//! white for zero and black for 16384. The sum is
//! `examples/jsm/gpgpu/PrefixSum.js`, ported as
//! `three_rs::addons::gpgpu::PrefixSum`: with subgroups it is three dispatches
//! of 16 workgroups, one and 16.
//!
//! Not here is the GUI, one button that logs the sums and checks them, which
//! `tests/prefix_sum_frames.rs` does. `docs/webgpu_compute_prefix_sum-progress.md`
//! has the grading.
//!
//! Run with `cargo run --example webgpu_compute_prefix_sum [out.png] [steps]`,
//! where `steps` is how many times the page's timer has fired.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::gpgpu::{PrefixSum, PrefixSumOptions};
use three_rs::nodes::node::FnDef;
use three_rs::nodes::tsl::{
    block, call, instance_index, join, shader_fn, storage_data, to_const, to_var, uint, uv,
    vec2_join, vec4, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::utils::now_ms;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const size = 16384;`
pub const SIZE: u32 = 16384;

/// `getGridDimensions( reductionArray )`
fn get_grid_dimensions(length: u32) -> (u32, u32) {
    let root = f64::from(length).sqrt();
    let grid_width = if root % 2.0 == 0.0 {
        root as u32
    } else {
        f64::from(length / 2).sqrt() as u32
    };
    (grid_width, length / grid_width)
}

/// `getElementIndex( uvNode, gridWidth, gridHeight )`
fn get_element_index() -> Rc<FnDef> {
    shader_fn(
        None,
        vec![
            ("uvNode", Type::Vec2),
            ("gridWidth", Type::U32),
            ("gridHeight", Type::U32),
        ],
        Type::U32,
        |args| {
            let (uv_node, grid_width, grid_height) = (&args[0], &args[1], &args[2]);
            let grid = vec2_join(vec![grid_width.to_float(), grid_height.to_float()]);
            let new_uv = to_const(None, uv_node.mul(grid));
            let pixel = to_const(
                None,
                join(
                    Type::UVec2,
                    vec![new_uv.x().floor().to_uint(), new_uv.y().floor().to_uint()],
                ),
            );
            grid_width.mul(pixel.y()).add(pixel.x())
        },
    )
}

/// `getColor( colorChanger, gridWidth, gridHeight )`: lighter for smaller.
fn get_color() -> Rc<FnDef> {
    shader_fn(
        None,
        vec![
            ("colorChanger", Type::F32),
            ("gridWidth", Type::F32),
            ("gridHeight", Type::F32),
        ],
        Type::Vec3,
        |args| {
            let subtracter = args[0].div(args[1].mul(args[2].clone()));
            let color = to_var(None, subtracter.one_minus().to(Type::Vec3));
            block(vec![color.clone()], color)
        },
    )
}

/// `createDisplayMesh( elementsStorage )`
fn create_display_mesh(elements: &StorageArray) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0x00ff00);

    let (grid_width, grid_height) = get_grid_dimensions(SIZE);
    let element_index = call(
        &get_element_index(),
        vec![uv(), uint(grid_width), uint(grid_height)],
    );
    let float = |v: u32| NodeRef::from(f64::from(v));
    let color = to_var(
        None,
        call(
            &get_color(),
            vec![
                elements.to_read_only().element(element_index).to_float(),
                float(grid_width),
                float(grid_height),
            ],
        ),
    );
    material.color_node = Some(color);

    Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material)
}

/// `computeReset`: ones again. As on the page it is an invocation for each
/// element though each writes four, so three in four write past the end, which
/// does nothing.
fn compute_reset(prefix_sum: &PrefixSum) -> ComputeFlow {
    let output = prefix_sum.output_vec().expect("a multiple of four");
    let mut flow = ComputeFlow::new(
        vec![output
            .element(instance_index())
            .assign(vec4(1.0, 1.0, 1.0, 1.0).to(Type::UVec4))],
        SIZE as usize,
    );
    flow.workgroup_size = [prefix_sum.workgroup_size(), 1, 1];
    flow
}

/// What the page builds before it has a device.
pub struct Page {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub plane: ObjectRef,
    /// `prefixSumModule`
    pub prefix_sum: PrefixSum,
    pub compute_reset: ComputeFlow,
}

pub fn page() -> Page {
    let aspect = INNER_WIDTH / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
    camera.object.position.z = 1.0;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x212121));

    let input = storage_data(&[1; SIZE as usize], Type::U32);
    let prefix_sum = PrefixSum::new(
        &input,
        PrefixSumOptions {
            is_inclusive: false,
            ..Default::default()
        },
    );
    let compute_reset = compute_reset(&prefix_sum);

    let plane = create_display_mesh(prefix_sum.output());
    scene.add(&plane);

    Page {
        scene,
        camera,
        plane,
        prefix_sum,
        compute_reset,
    }
}

pub struct App {
    pub renderer: Renderer,
    pub page: Page,
    /// `prefixSumComplete`: the plane shows the sums rather than ones.
    pub prefix_sum_complete: bool,
    /// When the pending `setTimeout( stepAnimation, 1000 )` is due.
    next_step: f64,
}

/// `init()`
pub fn init() -> App {
    let page = page();

    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    App {
        renderer,
        page,
        prefix_sum_complete: false,
        next_step: 0.0,
    }
}

/// `stepAnimation()`, without its timer.
pub fn step(app: &mut App) {
    if app.prefix_sum_complete {
        app.renderer.compute(&app.page.compute_reset).unwrap();
    } else {
        app.page.prefix_sum.compute(&mut app.renderer).unwrap();
    }
    app.prefix_sum_complete = !app.prefix_sum_complete;
}

/// `animate()`, and the timer: the first step is due at once.
pub fn animate(app: &mut App) {
    let now = now_ms();
    if now >= app.next_step {
        step(app);
        app.next_step = now + 1000.0;
    }
    render(app);
}

pub fn render(app: &mut App) {
    app.renderer.render(&app.page.scene, &mut app.page.camera);
}

/// `onWindowResize()`
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);

    let aspect = width / height;
    let camera = &mut app.page.camera;
    let frustum_height = camera.top - camera.bottom;
    camera.left = -frustum_height * aspect / 2.0;
    camera.right = frustum_height * aspect / 2.0;
    camera.update_projection_matrix();
}

/// The page has no controls.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "target/webgpu_compute_prefix_sum.png".to_string());
    let steps: u32 = args.next().map_or(1, |n| n.parse().expect("a step count"));

    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    for _ in 0..steps {
        step(&mut app);
    }
    render(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
