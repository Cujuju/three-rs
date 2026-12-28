//! Port of `three.js/examples/webgpu_compute_reduce.html` at r188, calling
//! the three-rs API in the same order the page's `init()` /
//! `stepAnimation()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Two sides, each summing its own 262144 ones with one of six algorithms,
//! once every four seconds: reduce, show the sum in green (red if it is
//! wrong), show the reduced buffer, reset. The page gives each side its own
//! renderer and half-width canvas; here one renderer draws each side into a
//! half-width target and copies the two onto the canvas next to each other.
//!
//! Not here: what the page builds out of HTML. That is the "Subgroup
//! Reduction Explanation" panel over the bottom of the frame, the
//! `GPUTimer` readout and the GUI with its buffer log.
//! [`Side::set_algorithm`] and [`Side::set_display`] are the GUI's two
//! menus. See `docs/webgpu_compute_reduce-progress.md`.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    block, call, if_else, if_then, instance_index, invocation_local_index,
    invocation_subgroup_index, join, loop_options, loop_options_update, loop_while,
    return_statement, shader_fn, storage_data, subgroup_add, subgroup_size, texture, to_assignable,
    to_const, to_var, uint, uniform_settable, uv, vec2, vec2_join, vec3, vec3_join,
    workgroup_array, workgroup_barrier, workgroup_id, StorageArray, WorkgroupArray,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::renderer::{RenderTargetOptions, SUBGROUP_FEATURES};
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

/// `const size = 262144;`
pub const SIZE: u32 = 262144;
/// `const gridDim = Math.sqrt( size );`
pub const GRID_DIM: u32 = 512;
/// `renderer.backend.device.limits.maxComputeWorkgroupSizeX`, which the page
/// reads once the first dispatch has gone through. Both three and three-rs
/// ask for a device with WebGPU's default limits, where it is 256.
pub const MAX_WORKGROUP_SIZE: u32 = 256;
/// `const workPerThread = 4;`
const WORK_PER_THREAD: u32 = 4;
/// `const numRows = workPerThread * 32;`
pub const NUM_ROWS: u32 = WORK_PER_THREAD * 32;
/// `const rowSize = divRoundUp( size, numRows );`
pub const ROW_SIZE: u32 = SIZE.div_ceil(NUM_ROWS);

/// `const algorithms`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    /// `'Reduce 0 (N/2)'`
    Reduce0,
    /// `'Reduce 1 (Naive Accumulate)'`
    Reduce1,
    /// `'Reduce 2 (Workgroup Reduction)'`
    Reduce2,
    /// `'Reduce 3 (Subgroup Reduce)'`
    Reduce3,
    /// `'Reduce 4 (Subgroup Optimized)'`
    Reduce4,
    /// `'Incorrect Baseline'`
    IncorrectBaseline,
}

/// `const displayModes`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode {
    /// `'Input Grid'`: the buffer, row by row.
    InputGrid,
    /// `'Input Log2'`: elements 1, 2, 4, 8, … as columns.
    InputLog2,
    /// `'Input Element 0'`: the sum, clamped so its green stays readable.
    InputElement0,
    /// `'Workgroup Sum Grid'`
    WorkgroupSumGrid,
}

/// `effectController.state`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    RunAlgo,
    Validate,
    Reset,
}

/// `.compute( count, [ workgroupSize ] ).setName( name )`
fn kernel(body: Vec<NodeRef>, count: u32, workgroup_size: u32, name: &str) -> ComputeFlow {
    let mut flow = ComputeFlow::new(body, count as usize);
    flow.workgroup_size = [workgroup_size, 1, 1];
    flow.name = Some(name.into());
    flow
}

/// `const pow2Ceil = Fn( ( [ x ] ) => { … }, { x: 'uint', return: 'uint' } )`
fn pow2_ceil(x: NodeRef) -> NodeRef {
    let def = shader_fn(None, vec![("x", Type::U32)], Type::U32, |params| {
        let x = &params[0];
        let val = to_var(Some("val"), x.sub(uint(1)));
        let mut body = vec![
            if_then(x.equal(uint(0)), vec![return_statement(uint(1))]),
            val.clone(),
        ];
        for shift in [1, 2, 4, 8, 16] {
            body.push(val.assign(val.bit_or(val.shift_right(uint(shift)))));
        }
        block(body, val.add(uint(1)))
    });
    call(&def, vec![x])
}

/// `computeReduce0Fn.compute( i, [ maxWorkgroupSize ] )` for each halving:
/// element `i` takes in element `i + numThreadsDispatched`.
fn reduce_0(input: &StorageArray, num_threads_dispatched: &NodeRef) -> Vec<ComputeFlow> {
    let mut calls = Vec::new();
    let mut i = SIZE / 2;
    while i >= 1 {
        let other = instance_index().add(num_threads_dispatched.clone());
        calls.push(kernel(
            vec![input
                .element(instance_index())
                .add_assign(input.element(other))],
            i,
            MAX_WORKGROUP_SIZE,
            "Reduction / Pairwise",
        ));
        i /= 2;
    }
    calls
}

/// `createReduce1Fn( … )`: every invocation strides through the buffer by
/// `dispatchSize` and writes its own sum.
fn create_reduce_1(
    input: &StorageArray,
    dispatch_size: u32,
    num_elements: u32,
    workgroup_size: u32,
) -> ComputeFlow {
    let dispatch = to_var(Some("dispatchSize"), uint(dispatch_size));
    let t_sum = to_var(None, uint(0));
    let k = to_var(Some("k"), instance_index());
    let accumulate = loop_while(k.less_than(uint(num_elements)), || {
        vec![
            t_sum.add_assign(input.element(k.clone())),
            k.add_assign(dispatch.clone()),
        ]
    });
    let store = input.element(instance_index()).assign(t_sum.clone());

    kernel(
        vec![dispatch, t_sum, k, accumulate, store],
        dispatch_size,
        workgroup_size,
        "Reduction / Naive Accumulation",
    )
}

/// `createReduce2Fn( … )`: as Reduce 1 into workgroup memory, which each
/// workgroup then folds in half until invocation 0 has its sum.
///
/// The page's own data race is kept: the first dispatch's workgroup `n` ends by
/// writing element `n`, and workgroup 0 reads elements 0 to 255 in its first
/// pass. Should workgroup 0 start after another has finished, the sum is wrong
/// and the plane validates red, there as here.
fn create_reduce_2(input: &StorageArray, dispatch_size: u32, num_elements: u32) -> ComputeFlow {
    let workgroup_size = MAX_WORKGROUP_SIZE;
    let t_sum = workgroup_array(Type::U32, workgroup_size as usize);
    let local = invocation_local_index();
    let k = to_var(Some("k"), instance_index());

    let accumulate = loop_while(k.less_than(uint(num_elements)), || {
        vec![
            t_sum
                .element(local.clone())
                .add_assign(input.element(k.clone())),
            k.add_assign(uint(dispatch_size)),
        ]
    });

    let fold = loop_while(k.greater_than(uint(0)), || {
        let other = || local.add(k.clone());
        vec![
            if_then(
                local
                    .less_than(k.clone())
                    .and(other().less_than(uint(workgroup_size))),
                vec![t_sum
                    .element(local.clone())
                    .add_assign(t_sum.element(other()))],
            ),
            workgroup_barrier(),
            k.div_assign(uint(2)),
        ]
    });

    kernel(
        vec![
            k.clone(),
            t_sum.element(local.clone()).assign(uint(0)),
            accumulate,
            workgroup_barrier(),
            // Reset the loop condition (account for numWorkgroups % 2 != 0)
            k.assign(pow2_ceil(uint(workgroup_size)).div(uint(2))),
            fold,
            if_then(
                local.equal(uint(0)),
                vec![input
                    .element(workgroup_id().x())
                    .assign(t_sum.element(uint(0)))],
            ),
        ],
        dispatch_size,
        workgroup_size,
        "Reduction / Workgroup",
    )
}

/// `createSubgroupArray( type, workgroupSize )`: enough elements for the
/// smallest subgroups there are, of 4.
fn create_subgroup_array(workgroup_size: u32) -> WorkgroupArray {
    workgroup_array(Type::U32, (workgroup_size / 4) as usize)
}

/// `RowReduce( … )`: each invocation adds up `workPerThread` neighbours in
/// every block of its workgroup's row.
fn row_reduce(
    input: &StorageArray,
    total: &NodeRef,
    row_offset: &NodeRef,
    current_row_size: NodeRef,
    workgroup_size: u32,
) -> Vec<NodeRef> {
    let work_per_thread = uint(WORK_PER_THREAD);
    let block_size = to_const(None, uint(workgroup_size).mul(work_per_thread.clone()));
    let block = to_var(Some("block"), uint(0));
    let block_limiter = to_var(
        Some("blockLimiter"),
        current_row_size.div(block_size.clone()),
    );

    let blocks = loop_while(block.less_than(block_limiter.clone()), || {
        let block_offset = block.mul(block_size.clone());
        let start_thread = block_offset.add(invocation_local_index().mul(work_per_thread.clone()));
        let local_thread_offset = to_var(Some("localThreadOffset"), uint(0));
        let threads = loop_while(local_thread_offset.less_than(work_per_thread), || {
            let index = row_offset
                .add(start_thread)
                .add(local_thread_offset.clone());
            vec![
                total.add_assign(input.element(index)),
                local_thread_offset.add_assign(uint(1)),
            ]
        });
        vec![
            local_thread_offset,
            threads,
            // Increment up a block
            block.add_assign(uint(1)),
        ]
    });

    vec![block, block_limiter, blocks]
}

/// `WorkgroupReduce( … )`: one `subgroupAdd` over the invocations, then one
/// over the subgroups' sums for as long as there is more than one.
fn workgroup_reduce(total: &NodeRef, workgroup_size: u32) -> Vec<NodeRef> {
    let subgroup_sums = create_subgroup_array(workgroup_size);
    let local = invocation_local_index();
    let delta = to_var(Some("delta"), uint(workgroup_size).div(subgroup_size()));
    let subgroup_meta_rank = local.div(subgroup_size());

    let levels = loop_while(delta.to_float().greater_than(1.0), || {
        vec![
            if_then(
                invocation_subgroup_index().equal(uint(0)),
                // Each subgroup will populate the subgroupSums array
                vec![subgroup_sums
                    .element(subgroup_meta_rank)
                    .assign(total.clone())],
            ),
            workgroup_barrier(),
            total.assign(
                local
                    .less_than(delta.clone())
                    .select(subgroup_sums.element(local.clone()), uint(0))
                    .uniform_flow(),
            ),
            total.assign(subgroup_add(total.clone())),
            delta.div_assign(subgroup_size()),
        ]
    });

    vec![total.assign(subgroup_add(total.clone())), delta, levels]
}

/// `createReduce3Fn( … )`: one workgroup to a row of 2048.
fn create_reduce_3(
    input: &StorageArray,
    intermediate: &StorageArray,
    workgroup_size: u32,
    count: u32,
    name: &str,
) -> ComputeFlow {
    let input_size = uint(input.count() as u32);
    let row_offset = to_const(None, workgroup_id().x().mul(uint(ROW_SIZE)));
    let current_row_size = row_offset
        .add(uint(ROW_SIZE))
        .greater_than(input_size.clone())
        .select(
            input_size
                .greater_than(row_offset.clone())
                .select(input_size.sub(row_offset.clone()), uint(0))
                .uniform_flow(),
            uint(ROW_SIZE),
        )
        .uniform_flow();

    let total = to_var(Some("total"), uint(0));
    let mut body = vec![total.clone()];
    body.extend(row_reduce(
        input,
        &total,
        &row_offset,
        current_row_size,
        workgroup_size,
    ));
    body.extend(workgroup_reduce(&total, workgroup_size));
    body.push(if_then(
        invocation_local_index().equal(uint(0)),
        vec![intermediate.element(workgroup_id().x()).assign(total)],
    ));

    kernel(body, count, workgroup_size, name)
}

/// `createReduce4Fn( … )`, after b0nes164: `vec4` loads that a whole subgroup
/// makes contiguous, then a tree of `subgroupAdd`s in workgroup memory.
fn create_reduce_4(input: &StorageArray, intermediate: &StorageArray) -> ComputeFlow {
    const ELEMENTS_PER_VEC4: u32 = 4;
    let workgroup_size = MAX_WORKGROUP_SIZE;
    // The number of individual elements a single workgroup will access
    let partition_size = workgroup_size * WORK_PER_THREAD * ELEMENTS_PER_VEC4;
    let vec_size = SIZE.div_ceil(ELEMENTS_PER_VEC4);
    let num_workgroups = SIZE.div_ceil(partition_size);
    let num_invocations = num_workgroups * workgroup_size;

    let uvec4 = |v: u32| join(Type::UVec4, vec![uint(v), uint(v), uint(v), uint(v)]);
    let work_per_thread = uint(WORK_PER_THREAD);
    let local = invocation_local_index();

    let per_subgroup_reduction_array = create_subgroup_array(workgroup_size);

    // Each subgroup block scans across 4 subgroups. So when we move into a new
    // subgroup, align that subgroups' accesses to the next 4 subgroups
    let subgroup_meta_rank = to_const(None, local.div(subgroup_size()));
    let subgroup_offset = to_assignable(
        subgroup_meta_rank
            .mul(subgroup_size())
            .mul(work_per_thread.clone()),
    );
    // Per workgroup, offset by number of vectorized elements scanned per workgroup
    let workgroup_offset = workgroup_id()
        .x()
        .mul(uint(MAX_WORKGROUP_SIZE).mul(work_per_thread.clone()));
    let start_thread = to_assignable(subgroup_offset.add(workgroup_offset));
    let subgroup_reduction = to_assignable(uint(0));

    // Each thread will accumulate values from across 'workPerThread' subgroups
    let scan = |value: NodeRef| {
        loop_options(
            "currentSubgroupInBlock",
            Type::U32,
            uint(0),
            work_per_thread.clone(),
            "<",
            |_| {
                vec![
                    subgroup_reduction.add_assign(value),
                    start_thread.add_assign(subgroup_size()),
                ]
            },
        )
    };
    let last = || uint(num_workgroups).sub(uint(1));
    let value = input.element(start_thread.clone());

    let mut body = vec![
        subgroup_meta_rank.clone(),
        subgroup_offset.clone(),
        subgroup_offset.add_assign(invocation_subgroup_index()),
        start_thread.clone(),
        subgroup_reduction.clone(),
        if_then(
            workgroup_id().x().less_than(last()),
            vec![scan(uvec4(1).dot(value.clone()))],
        ),
        // Ensure that the last workgroup does not access out of bounds indices
        if_then(
            workgroup_id().x().equal(last()),
            vec![scan(
                start_thread
                    .less_than(uint(vec_size))
                    .select(value, uvec4(0))
                    .uniform_flow()
                    .dot(uvec4(1)),
            )],
        ),
        subgroup_reduction.assign(subgroup_add(subgroup_reduction.clone())),
        // Delegate one thread per subgroup to assign each subgroup's reduction to the workgroup array
        if_then(
            invocation_subgroup_index().equal(uint(0)),
            vec![per_subgroup_reduction_array
                .element(subgroup_meta_rank)
                .assign(subgroup_reduction.clone())],
        ),
        workgroup_barrier(),
    ];

    // WORKGROUP LEVEL REDUCE

    let subgroup_size_log = to_var(
        Some("subgroupSizeLog"),
        subgroup_size().count_trailing_zeros(),
    );
    let spine_size = to_const(
        None,
        uint(workgroup_size).shift_right(subgroup_size_log.clone()),
    );
    let spine_size_log = to_var(Some("spineSizeLog"), spine_size.count_trailing_zeros());
    // Align size to powers of subgroupSize
    let squared_subgroup_log =
        to_assignable(spine_size_log.add(subgroup_size_log.clone()).sub(uint(1)));
    let aligned_size = to_var(
        Some("alignedSize"),
        uint(1).shift_left(squared_subgroup_log.clone()),
    );
    let offset = to_assignable(uint(0));

    // In cases where the number of subgroups in a workgroup is greater than the
    // subgroup size itself, we need to iterate over the array again to capture
    // all the data in the workgroup array buffer
    let levels = loop_options_update(
        "j",
        Type::U32,
        subgroup_size(),
        aligned_size.clone(),
        "<=",
        "<<= subgroupSizeLog",
        |_| {
            let subgroup_index = to_const(
                None,
                local.add(uint(1)).shift_left(offset.clone()).sub(uint(1)),
            );
            let is_valid_subgroup_index = to_var(
                Some("isValidSubgroupIndex"),
                subgroup_index.less_than(spine_size.clone()),
            );
            // Set toVar to ensure subgroupAdd executes before (not within) the if statement.
            let t = to_var(
                Some("t"),
                subgroup_add(
                    is_valid_subgroup_index
                        .select(
                            per_subgroup_reduction_array.element(subgroup_index.clone()),
                            uint(0),
                        )
                        .uniform_flow(),
                ),
            );
            vec![
                is_valid_subgroup_index.clone(),
                t.clone(),
                if_then(
                    is_valid_subgroup_index,
                    vec![per_subgroup_reduction_array
                        .element(subgroup_index)
                        .assign(t)],
                ),
                // Ensure all threads have completed work
                workgroup_barrier(),
                offset.add_assign(subgroup_size_log.clone()),
            ]
        },
    );

    body.extend([
        subgroup_size_log.clone(),
        spine_size_log,
        squared_subgroup_log.clone(),
        squared_subgroup_log.div_assign(subgroup_size_log.clone()),
        squared_subgroup_log.mul_assign(subgroup_size_log),
        aligned_size,
        offset,
        levels,
        // Assign single thread from workgroup to assign workgroup reduction
        if_then(
            local.equal(uint(0)),
            vec![intermediate
                .element(workgroup_id().x())
                .assign(per_subgroup_reduction_array.element(spine_size.sub(uint(1))))],
        ),
    ]);

    kernel(
        body,
        num_invocations,
        MAX_WORKGROUP_SIZE,
        "Reduction / Vectorized Subgroup",
    )
}

/// One of the page's two `init( leftSideDisplay )`s.
pub struct Side {
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub plane: ObjectRef,
    /// `inputStorage`
    pub input: StorageArray,
    /// `inputVectorizedStorage`: a buffer of its own, which nothing writes.
    pub input_vectorized: StorageArray,
    /// `workgroupSumsStorage`
    pub workgroup_sums: StorageArray,
    /// The `highlight` uniform: 1 colours the plane by whether the sum is right.
    highlight_node: NodeRef,
    pub highlight: SettableValue,
    num_threads_dispatched_node: NodeRef,
    num_threads_dispatched: SettableValue,
    grid_node: [NodeRef; 2],
    pub compute_reset_buffer: ComputeFlow,
    pub compute_reset_workgroup_sums: ComputeFlow,
    algorithm: Algorithm,
    /// `calls[ algorithm ]`
    pub calls: Vec<ComputeFlow>,
    state: State,
    /// When the pending `setTimeout( stepAnimation, 1000 )` is due.
    next_step: f64,
    /// The side's canvas.
    canvas: RenderTarget,
    quad: QuadMesh,
}

impl Side {
    /// A side over `array`, which the page fills with ones.
    pub fn new(array: &[u32], left: bool, algorithm: Algorithm) -> Self {
        assert_eq!(array.len(), SIZE as usize);

        let aspect = (INNER_WIDTH / 2.0) / INNER_HEIGHT;
        let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
        camera.object.position.z = 1.0;

        let mut scene = Scene::new();

        // Represents array of data as uints in compute shader.
        let input = storage_data(array, Type::U32);
        // Represents array of data as vec4s in compute shader;
        let input_vectorized = storage_data(array, Type::UVec4);
        let workgroup_sums = storage_data(&[0; NUM_ROWS as usize], Type::U32);

        let (highlight_node, highlight) = uniform_settable(Type::F32, vec![0.0]);
        let (num_threads_dispatched_node, num_threads_dispatched) =
            uniform_settable(Type::F32, vec![f64::from(SIZE / 2)]);
        let grid = || uniform_settable(Type::F32, vec![f64::from(GRID_DIM)]).0;

        // Re-initialize compute buffer
        let compute_reset_buffer = kernel(
            vec![input.element(instance_index()).assign(uint(1))],
            SIZE,
            64,
            "Reduction / Reset Buffer",
        );
        // 256 invocations over 128 rows, as the page has it: the stores past
        // the end are out of bounds, which WebGPU discards or clamps.
        let compute_reset_workgroup_sums = kernel(
            vec![workgroup_sums.element(instance_index()).assign(uint(0))],
            256,
            64,
            "Reduction / Reset Workgroup Sums",
        );

        scene.set_background(Color::from_hex(if left { 0x313131 } else { 0x212121 }));

        let plane = Mesh::new(
            Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
            MeshBasicNodeMaterial::new(),
        );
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
        let mut copy = MeshBasicNodeMaterial::new();
        copy.color_node = Some(texture(&canvas.texture()).rgb());

        let mut side = Self {
            scene,
            camera,
            plane,
            input,
            input_vectorized,
            workgroup_sums,
            highlight_node,
            highlight,
            num_threads_dispatched_node,
            num_threads_dispatched,
            grid_node: [grid(), grid()],
            compute_reset_buffer,
            compute_reset_workgroup_sums,
            algorithm,
            calls: Vec::new(),
            state: State::RunAlgo,
            next_step: 0.0,
            canvas,
            quad: QuadMesh::new(copy),
        };
        side.set_algorithm(algorithm);
        side.set_display(if left {
            DisplayMode::InputLog2
        } else {
            DisplayMode::InputElement0
        });
        side
    }

    /// `gui.add( effectController, 'algo', algorithms )`. It takes effect the
    /// next time the side gets round to running one.
    pub fn set_algorithm(&mut self, algorithm: Algorithm) {
        self.algorithm = algorithm;
        self.calls = self.create_calls(algorithm);
    }

    /// `calls[ algorithm ]`. The page builds all six up front; a node graph
    /// costs nothing on the GPU until it is dispatched.
    pub fn create_calls(&self, algorithm: Algorithm) -> Vec<ComputeFlow> {
        const MAX: u32 = MAX_WORKGROUP_SIZE;
        let input = &self.input;
        let sums = &self.workgroup_sums;
        let reduce_sums =
            || create_reduce_3(sums, input, 32, 32, "Reduction / Reduce Workgroup Sums");

        match algorithm {
            Algorithm::Reduce0 => reduce_0(input, &self.num_threads_dispatched_node),
            Algorithm::Reduce1 => vec![
                // Accumulation
                create_reduce_1(input, MAX * MAX, SIZE, MAX),
                // 1 Block accumulation
                create_reduce_1(input, MAX, MAX * MAX, MAX),
                // Final result
                create_reduce_1(input, 1, MAX, 1),
            ],
            Algorithm::Reduce2 => vec![
                // Accumulate within workgroups
                create_reduce_2(input, MAX * MAX, SIZE),
                // 1 Block accumulation
                create_reduce_2(input, MAX, MAX),
            ],
            Algorithm::Reduce3 => vec![
                create_reduce_3(
                    input,
                    sums,
                    MAX,
                    MAX * NUM_ROWS,
                    "Reduction / Reduce Workgroups",
                ),
                reduce_sums(),
            ],
            Algorithm::Reduce4 => {
                vec![create_reduce_4(&self.input_vectorized, sums), reduce_sums()]
            }
            Algorithm::IncorrectBaseline => vec![kernel(
                vec![input.element(instance_index()).assign(uint(99999))],
                SIZE,
                64,
                "Reduction / Baseline",
            )],
        }
    }

    /// `getColor( bufferToCheck, colorChanger, width, height )`
    fn get_color(&self, color_changer: &NodeRef, cells: NodeRef) -> (Vec<NodeRef>, NodeRef) {
        let subtracter = to_const(None, color_changer.to_float().div(cells));
        let shade = || subtracter.one_minus();
        let zero = || three_rs::nodes::tsl::float(0.0);
        let color = to_var(None, shade().to(Type::Vec3));

        // Validate that element 0 is equal to expected result of reduction
        let validate = if_then(
            self.highlight_node.equal(1.0),
            vec![if_else(
                self.input.element(uint(0)).equal(uint(SIZE)),
                vec![color.assign(vec3_join(vec![zero(), shade(), zero()]))],
                vec![color.assign(vec3_join(vec![shade(), zero(), zero()]))],
            )],
        );
        (vec![color.clone(), validate], color)
    }

    /// `displayNodes[ mode ]`
    pub fn display_node(&self, mode: DisplayMode) -> NodeRef {
        let grid = |width: NodeRef, height: NodeRef| {
            let new_uv = to_const(None, uv().mul(vec2_join(vec![width, height])));
            to_const(
                None,
                join(
                    Type::UVec2,
                    vec![new_uv.x().floor().to_uint(), new_uv.y().floor().to_uint()],
                ),
            )
        };
        let [grid_width, grid_height] = &self.grid_node;
        let cells = grid_width.mul(grid_height.clone());

        let (value, cells) = match mode {
            DisplayMode::InputGrid => {
                // `gridDisplayWidth` / `gridDisplayHeight`: two more uniforms
                // of the same value.
                let display = || uniform_settable(Type::F32, vec![f64::from(GRID_DIM)]).0;
                let (width, height) = (display(), display());
                let pixel = grid(width.clone(), height);
                let index = width.to_uint().mul(pixel.y()).add(pixel.x());
                (self.input.element(index), cells)
            }
            DisplayMode::InputLog2 => {
                let columns = f64::from(SIZE).log2();
                let new_uv = uv().mul(vec2(columns, columns)).mul(1.0);
                let index = uint(1).shift_left(new_uv.x().to_uint());
                (self.input.element(index), cells)
            }
            // Clamp display of single element to shade where green is still readable
            DisplayMode::InputElement0 => (
                self.input.element(uint(0)).clamp(uint(0), uint(SIZE / 2)),
                cells,
            ),
            DisplayMode::WorkgroupSumGrid => {
                let (width, height) = (uint(8), uint(16));
                let pixel = grid(width.to_float(), height.to_float());
                let index = width.mul(pixel.y()).add(pixel.x());
                (
                    self.workgroup_sums.element(index),
                    width.mul(height).to_float(),
                )
            }
        };

        let color_changer = to_var(None, uint(0));
        let color = to_var(Some("color"), vec3(0.0, 0.0, 0.0));
        let (get_color, result) = self.get_color(&color_changer, cells);
        let mut body = vec![
            color_changer.clone(),
            color.clone(),
            color_changer.assign(value),
        ];
        body.extend(get_color);
        body.push(color.assign(result));
        block(body, color)
    }

    /// `gui.add( effectController, 'displayMode', displayModes )`:
    /// `material.colorNode = displayNodes[ mode ]; material.needsUpdate = true;`
    pub fn set_display(&mut self, mode: DisplayMode) {
        let node = self.display_node(mode);
        if let Some(material) = self
            .plane
            .borrow_mut()
            .mesh_mut()
            .and_then(|mesh| mesh.material.as_mut())
        {
            material.color_node = Some(node);
            material.set_needs_update();
        }
    }

    /// The first half of `stepAnimation()`: what the state dispatches.
    fn step(&mut self, renderer: &mut Renderer) {
        match self.state {
            State::Reset => {
                renderer.compute(&self.compute_reset_buffer).unwrap();
                renderer
                    .compute(&self.compute_reset_workgroup_sums)
                    .unwrap();
            }
            State::RunAlgo => {
                let mut m = SIZE / 2;
                for call in &self.calls {
                    if self.algorithm == Algorithm::Reduce0 {
                        self.num_threads_dispatched.set(vec![f64::from(m)]);
                        m /= 2;
                    }
                    renderer.compute(call).unwrap();
                }
            }
            State::Validate => {}
        }
    }

    /// Its second half, after the render: what the next state is, and whether
    /// the frames until then validate.
    fn validate_next_state(&mut self) {
        self.state = match self.state {
            State::RunAlgo => {
                self.highlight.set(vec![1.0]);
                State::Validate
            }
            State::Validate => {
                self.highlight.set(vec![0.0]);
                State::Reset
            }
            State::Reset => State::RunAlgo,
        };
    }
}

pub struct App {
    pub renderer: Renderer,
    pub sides: [Side; 2],
    width: f64,
    height: f64,
}

pub fn init() -> App {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // The page needs subgroups for its right side and has no way round it.
    let right = if renderer.features().contains(SUBGROUP_FEATURES) {
        Algorithm::Reduce4
    } else {
        eprintln!("webgpu_compute_reduce: no subgroups here, the right side runs Reduce 2");
        Algorithm::Reduce2
    };

    let array = vec![1; SIZE as usize];
    let sides = [
        Side::new(&array, true, Algorithm::Reduce0),
        Side::new(&array, false, right),
    ];

    for side in &sides {
        // Unfortunately, need to arbitrarily run compute shader to get access to device limits
        renderer.compute(&side.compute_reset_buffer).unwrap();
    }

    App {
        renderer,
        sides,
        width: INNER_WIDTH,
        height: INNER_HEIGHT,
    }
}

/// Both sides' `animate()`, and their `stepAnimation()` when it is due. The
/// first step is due at once: the e2e harness runs a `setTimeout` callback
/// without waiting for its delay.
pub fn animate(app: &mut App) {
    let now = now_ms();

    for side in &mut app.sides {
        let due = now >= side.next_step;
        if due {
            side.step(&mut app.renderer);
        }

        app.renderer.set_render_target(Some(side.canvas.clone()));
        app.renderer.render(&side.scene, &mut side.camera);

        if due {
            side.validate_next_state();
            side.next_step = now + 1000.0;
        }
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

/// Both sides' `onWindowResize()`.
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

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_reduce.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
