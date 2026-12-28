//! Port of `three.js/examples/webgpu_compute_sort_bitonic.html` at r188,
//! calling the three-rs API in the same order the page's `initBitonicSort()` /
//! `initGlobalSwapOnly()` / `stepAnimation()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Two sides, each sorting its own shuffle of 0 to 16383 one swap every 100
//! milliseconds. The left uses the `BitonicSort` addon, which does what fits in
//! a workgroup there and is done in 36 steps; the right swaps in storage
//! buffers only and takes 105. The colours say which halves the next swap
//! compares. The page gives each side its own renderer and half-width canvas;
//! here one renderer draws each side into a half-width target and copies the
//! two onto the canvas next to each other.
//!
//! Not here: the page's HTML captions and its GUI. [`App::highlight`] is the
//! GUI's one menu. See `docs/webgpu_compute_sort_bitonic-progress.md`.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::gpgpu::bitonic_sort::{
    get_bitonic_disperse_indices, get_bitonic_flip_indices, step_type,
};
use three_rs::addons::gpgpu::BitonicSort;
use three_rs::nodes::node::{FnDef, SettableValue};
use three_rs::nodes::tsl::{
    block, call, if_else, if_then, instance_index, instanced_array, join, shader_fn, storage_data,
    texture, to_const, to_var, uint, uniform_settable, uv, vec2_join, StorageArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::testing::DeterministicRandom;
use three_rs::utils::now_ms;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    PerspectiveCamera, QuadMesh, RenderTarget, Renderer, RendererParameters, Scene, TextureFilter,
    TextureType,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const size = 16384;`
pub const SIZE: u32 = 16384;
/// `const gridDim = Math.sqrt( size );`
pub const GRID_DIM: u32 = 128;
/// `const MAX_STEPS = getNumSteps();`
pub const MAX_STEPS: u32 = {
    let n = SIZE.ilog2();
    n * (n + 1) / 2
};

/// `effectController`'s uniforms, which both sides' planes read.
struct EffectController {
    grid_width: NodeRef,
    grid_height: NodeRef,
    highlight: NodeRef,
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

/// `randomizeDataArray( array )`
fn randomize_data_array(array: &mut [u32], random: &mut DeterministicRandom) {
    for current in (0..array.len()).rev() {
        let picked = (random.next() * (current + 1) as f64) as usize;
        array.swap(current, picked);
    }
}

/// `createDisplayMesh()` and `createDisplayMesh2()`, which differ in which
/// step has no colours and where the span is: `algo` is the element that holds
/// the step, `none` the step, `block_height` the element that holds the span.
fn create_display_mesh(
    controller: &EffectController,
    elements: &StorageArray,
    algo: NodeRef,
    none: u32,
    block_height: NodeRef,
) -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::new();

    let EffectController {
        grid_width,
        grid_height,
        highlight,
    } = controller;
    let element_index = to_const(
        None,
        call(
            &get_element_index(),
            vec![uv(), grid_width.to_uint(), grid_height.to_uint()],
        ),
    );
    let color = to_var(
        None,
        call(
            &get_color(),
            vec![
                elements.element(element_index.clone()).to_float(),
                grid_width.clone(),
                grid_height.clone(),
            ],
        ),
    );

    let bool_check = to_const(
        None,
        element_index
            .modulo(block_height.clone())
            .less_than(block_height.div(uint(2)))
            .to_int(),
    );
    let highlighted = if_then(
        highlight.equal(1.0).and(algo.equal(uint(none)).not()),
        vec![
            color.z().assign(
                algo.less_than_equal(uint(step_type::DISPERSE_LOCAL))
                    .to_float(),
            ),
            color.x().mul_assign(bool_check.to_float()),
            color.y().mul_assign(
                bool_check
                    .sub(three_rs::nodes::tsl::int(1))
                    .abs()
                    .to_float(),
            ),
        ],
    );
    material.color_node = Some(block(
        vec![element_index, color.clone(), highlighted],
        color,
    ));

    Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material)
}

/// `fn().compute( count ).setName( name )`
fn kernel(body: Vec<NodeRef>, count: u32, name: &str) -> ComputeFlow {
    let mut flow = ComputeFlow::new(body, count as usize);
    flow.name = Some(format!("Bitonic Sort / {name}"));
    flow
}

/// `to.element( instanceIndex ).assign( from.element( instanceIndex ) )`
fn copy(from: &StorageArray, to: &StorageArray, name: &str) -> ComputeFlow {
    kernel(
        vec![to
            .element(instance_index())
            .assign(from.element(instance_index()))],
        SIZE,
        name,
    )
}

/// The kernels and buffers of `initGlobalSwapOnly()`.
pub struct GlobalSwaps {
    /// `infoStorage`: the step type, two (which nothing reads) and the highest
    /// block height so far.
    pub info: StorageArray,
    /// `nextBlockHeightStorage`
    pub next_block_height: StorageArray,
    pub compute_bitonic_step: ComputeFlow,
    pub compute_align_current: ComputeFlow,
    pub compute_set_algo: ComputeFlow,
    pub compute_reset_algo: ComputeFlow,
}

impl GlobalSwaps {
    fn new(current: &StorageArray, temp: &StorageArray) -> Self {
        let info = storage_data(&[step_type::FLIP_GLOBAL, 2, 2], Type::U32).set_name("TheInfo");
        let next_block_height_storage = storage_data(&[2], Type::U32).set_name("NextBlockHeight");

        // Swap the elements in local storage
        let global_compare_and_swap = |idx: NodeRef| {
            let (before, after) = (|| idx.x(), || idx.y());
            // If the later element is less than the current element
            if_else(
                current
                    .element(after())
                    .less_than(current.element(before())),
                // Apply the swapped values to temporary storage.
                vec![
                    temp.element(before()).assign(current.element(after())),
                    temp.element(after()).assign(current.element(before())),
                ],
                // Otherwise apply the existing values to temporary storage.
                vec![
                    temp.element(before()).assign(current.element(before())),
                    temp.element(after()).assign(current.element(after())),
                ],
            )
        };

        let next_block_height = to_var(None, next_block_height_storage.element(uint(0)));
        let next_algo = to_var(None, info.element(uint(0)));
        let flip = to_const(
            None,
            get_bitonic_flip_indices(instance_index(), next_block_height.clone()),
        );
        let disperse = to_const(
            None,
            get_bitonic_disperse_indices(instance_index(), next_block_height.clone()),
        );
        let compute_bitonic_step = kernel(
            vec![
                next_block_height,
                next_algo.clone(),
                if_else(
                    next_algo.equal(uint(step_type::FLIP_GLOBAL)),
                    vec![global_compare_and_swap(flip)],
                    vec![if_then(
                        next_algo.equal(uint(step_type::DISPERSE_GLOBAL)),
                        vec![global_compare_and_swap(disperse)],
                    )],
                ),
            ],
            SIZE / 2,
            "Compare and Swap",
        );

        let next_block_height = to_var(None, next_block_height_storage.element(uint(0)));
        let next_algo = info.element(uint(0));
        let highest_block_height = to_var(None, info.element(uint(2)));
        let compute_set_algo = kernel(
            vec![
                next_block_height.clone(),
                highest_block_height.clone(),
                next_block_height.div_assign(uint(2)),
                if_else(
                    next_block_height.equal(uint(1)),
                    vec![
                        highest_block_height.mul_assign(uint(2)),
                        if_else(
                            highest_block_height.equal(uint(SIZE * 2)),
                            vec![
                                next_algo.assign(uint(step_type::NONE)),
                                next_block_height.assign(uint(0)),
                            ],
                            vec![
                                next_algo.assign(uint(step_type::FLIP_GLOBAL)),
                                next_block_height.assign(highest_block_height.clone()),
                            ],
                        ),
                    ],
                    vec![next_algo.assign(uint(step_type::DISPERSE_GLOBAL))],
                ),
                next_block_height_storage
                    .element(uint(0))
                    .assign(next_block_height),
                info.element(uint(2)).assign(highest_block_height),
            ],
            1,
            "Advance Step",
        );

        let compute_reset_algo = kernel(
            vec![
                info.element(uint(0)).assign(uint(step_type::FLIP_GLOBAL)),
                next_block_height_storage.element(uint(0)).assign(uint(2)),
                info.element(uint(2)).assign(uint(2)),
            ],
            1,
            "Reset Step",
        );

        Self {
            info,
            next_block_height: next_block_height_storage,
            compute_bitonic_step,
            compute_align_current: copy(temp, current, "Copy Buffer"),
            compute_set_algo,
            compute_reset_algo,
        }
    }
}

/// What a side sorts with.
pub enum Sorter {
    /// `initBitonicSort()`
    Module(Box<BitonicSort>),
    /// `initGlobalSwapOnly()`
    GlobalSwapOnly(Box<GlobalSwaps>),
}

/// One `init…()` of the page: a canvas, a plane that shows a buffer, and the
/// kernels that sort it.
pub struct Side {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub plane: ObjectRef,
    /// `currentElementsStorage`
    pub elements: StorageArray,
    pub sorter: Sorter,
    pub compute_init: ComputeFlow,
    pub compute_reset_buffers: ComputeFlow,
    /// `currentStep`
    pub current_step: u32,
    /// When the pending `setTimeout( stepAnimation, … )` is due.
    next_step: f64,
    /// The side's canvas.
    canvas: RenderTarget,
    quad: QuadMesh,
}

impl Side {
    fn new(controller: &EffectController, random: &mut DeterministicRandom, left: bool) -> Self {
        let aspect = (INNER_WIDTH / 2.0) / INNER_HEIGHT;
        let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
        camera.object.position.z = 1.0;

        let mut scene = Scene::new();

        let mut array: Vec<u32> = (0..SIZE).collect();
        randomize_data_array(&mut array, random);

        let elements = storage_data(&array, Type::U32).set_name("Elements");
        let randomized = instanced_array(SIZE as usize, Type::U32).set_name("RandomizedElements");

        let (sorter, plane) = if left {
            let sort = BitonicSort::new(&elements, 64);
            let info = sort.info_storage();
            let plane = create_display_mesh(
                controller,
                &elements,
                info.element(uint(0)),
                step_type::SWAP_LOCAL,
                info.element(uint(1)),
            );
            (Sorter::Module(Box::new(sort)), plane)
        } else {
            let temp = storage_data(&array, Type::U32).set_name("Temp");
            let sort = GlobalSwaps::new(&elements, &temp);
            let plane = create_display_mesh(
                controller,
                &elements,
                sort.info.element(uint(0)),
                step_type::NONE,
                sort.next_block_height.to_read_only().element(uint(0)),
            );
            (Sorter::GlobalSwapOnly(Box::new(sort)), plane)
        };
        scene.set_background(Color::from_hex(if left { 0x313131 } else { 0x212121 }));
        scene.add(&plane);

        let mut options = RenderTargetOptions::default();
        options.texture_type = TextureType::HalfFloat;
        options.min_filter = TextureFilter::Nearest;
        options.mag_filter = TextureFilter::Nearest;
        let canvas = RenderTarget::new_with_options(
            (INNER_WIDTH / 2.0) as u32,
            INNER_HEIGHT as u32,
            options,
        )
        .unwrap();
        let mut to_page = MeshBasicNodeMaterial::new();
        to_page.color_node = Some(texture(&canvas.texture()).rgb());

        Self {
            scene,
            camera,
            plane,
            compute_init: copy(&elements, &randomized, "Initialize"),
            compute_reset_buffers: copy(&randomized, &elements, "Reset Buffers"),
            elements,
            sorter,
            current_step: 0,
            next_step: 0.0,
            canvas,
            quad: QuadMesh::new(to_page),
        }
    }

    /// The `currentStep` at which the side is sorted.
    pub fn last_step(&self) -> u32 {
        match &self.sorter {
            Sorter::Module(sort) => sort.step_count(),
            Sorter::GlobalSwapOnly(_) => MAX_STEPS,
        }
    }

    /// `stepAnimation()`, as far as its `setTimeout()`: the next swap, or the
    /// shuffled array again once it is sorted.
    pub fn step(&mut self, renderer: &mut Renderer) {
        if self.current_step < self.last_step() {
            match &mut self.sorter {
                Sorter::Module(sort) => sort.compute_step(renderer).unwrap(),
                Sorter::GlobalSwapOnly(sort) => {
                    renderer.compute(&sort.compute_bitonic_step).unwrap();
                    renderer.compute(&sort.compute_align_current).unwrap();
                    renderer.compute(&sort.compute_set_algo).unwrap();
                }
            }
            self.current_step += 1;
        } else {
            renderer.compute(&self.compute_reset_buffers).unwrap();
            if let Sorter::GlobalSwapOnly(sort) = &self.sorter {
                renderer.compute(&sort.compute_reset_algo).unwrap();
            }
            self.current_step = 0;
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub sides: [Side; 2],
    /// The GUI's `'Display Mode'`: 1 is `'Swap Zone Highlight'`, 0
    /// `'Elements'`.
    pub highlight: SettableValue,
    width: f64,
    height: f64,
}

/// Both sides, not yet on any GPU, and the GUI's `highlight`.
pub fn sides() -> ([Side; 2], SettableValue) {
    let uniform = |value: u32| uniform_settable(Type::F32, vec![f64::from(value)]);
    let (highlight_node, highlight) = uniform(1);
    let controller = EffectController {
        grid_width: uniform(GRID_DIM).0,
        grid_height: uniform(GRID_DIM).0,
        highlight: highlight_node,
    };

    // The page's `Math.random()`, which the left side draws from first.
    let mut random = DeterministicRandom::new();
    let sides = [true, false].map(|left| Side::new(&controller, &mut random, left));
    (sides, highlight)
}

pub fn init() -> App {
    let (sides, highlight) = sides();

    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    for side in &sides {
        renderer.compute(&side.compute_init).unwrap();
    }

    App {
        renderer,
        sides,
        highlight,
        width: INNER_WIDTH,
        height: INNER_HEIGHT,
    }
}

/// Both sides' `stepAnimation()` when it is due, and their `animate()`. The
/// first step is due at once, as in the page.
pub fn animate(app: &mut App) {
    let now = now_ms();

    for side in &mut app.sides {
        if now >= side.next_step {
            side.step(&mut app.renderer);
            let sorted = side.current_step == side.last_step();
            side.next_step = now + if sorted { 1000.0 } else { 100.0 };
        }
    }
    render(app);
}

/// Both sides' `animate()`.
pub fn render(app: &mut App) {
    for side in &mut app.sides {
        app.renderer.set_render_target(Some(side.canvas.clone()));
        app.renderer.render(&side.scene, &mut side.camera);
    }
    app.renderer.set_render_target(None);

    // The page's two canvases, `left: 0` and `left: 50%`.
    let half = app.width / 2.0;
    app.renderer.set_scissor_test(true);
    for (side, left) in app.sides.iter().zip([0.0, half]) {
        app.renderer.set_viewport(left, 0.0, half, app.height);
        app.renderer.set_scissor(left, 0.0, half, app.height);
        app.renderer.render_quad(&side.quad);
    }
    app.renderer.set_scissor_test(false);
}

/// `windowResizeCallback()` for both sides.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.width = width;
    app.height = height;
    app.renderer.set_size(width, height);

    let aspect = (width / 2.0) / height;
    let (canvas_width, canvas_height) = app.renderer.drawing_buffer_size();
    for side in &mut app.sides {
        side.canvas
            .set_size((canvas_width / 2).max(1), canvas_height.max(1));
        let camera = &mut side.camera;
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

/// `webgpu_compute_sort_bitonic [ out.png [ left right ] ]`: the frame after
/// `left` and `right` steps, one each unless given.
fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "target/webgpu_compute_sort_bitonic.png".to_string());
    let steps = [(); 2].map(|()| args.next().map_or(1, |n| n.parse().expect("a step count")));

    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    for (side, steps) in app.sides.iter_mut().zip(steps) {
        for _ in 0..steps {
            side.step(&mut app.renderer);
        }
    }
    render(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
