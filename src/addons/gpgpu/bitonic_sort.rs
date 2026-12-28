//! Port of `three.js/examples/jsm/gpgpu/BitonicSort.js` at r188: an in-place
//! sort of a storage buffer whose length is a power of two.
//!
//! A bitonic sort is a fixed sequence of compare-and-swap passes. The first
//! ones, over spans that fit in two workgroups' worth of elements, run in one
//! dispatch on workgroup memory. Each doubling of the span after that is a
//! global flip, some global disperses and one local disperse, and the global
//! ones ping-pong between the data and a buffer of the same size.
//!
//! `tests/nodes_bitonic_sort_wgsl.rs` checks every kernel against three's own
//! WGSL and `tests/bitonic_sort_frames.rs` what they sort.

use std::rc::Rc;

use crate::nodes::node::{FnDef, Lazy};
use crate::nodes::tsl::{
    block, call, float, if_else, instance_index, instanced_array, invocation_local_index, join,
    loop_options_update, max, min_of, shader_fn, storage_data, to_assignable, to_const, to_var,
    uint, workgroup_array, workgroup_barrier, workgroup_id, StorageArray, WorkgroupArray,
};
use crate::nodes::{ComputeFlow, NodeRef, Type};
use crate::{Error, Renderer};

/// `const StepType`: the first element of [`BitonicSort::info_storage`].
pub mod step_type {
    /// Nothing left to do. Only a page's own sort uses it.
    pub const NONE: u32 = 0;
    /// Swap all values within the local range of `workgroupSize * 2`.
    pub const SWAP_LOCAL: u32 = 1;
    /// The disperses that end a span, in workgroup memory.
    pub const DISPERSE_LOCAL: u32 = 2;
    /// Swap values within the global data buffer.
    pub const FLIP_GLOBAL: u32 = 3;
    /// A disperse too wide for workgroup memory.
    pub const DISPERSE_GLOBAL: u32 = 4;
}

/// What the two index functions share: `second( index % half, half )` is the
/// other end of the comparison, within its block.
fn indices(second: fn(&NodeRef, &NodeRef, &NodeRef) -> NodeRef) -> Rc<FnDef> {
    shader_fn(
        None,
        vec![("index", Type::U32), ("blockHeight", Type::U32)],
        Type::UVec2,
        move |args| {
            let (index, block_height) = (&args[0], &args[1]);
            let block_offset = to_const(
                None,
                index
                    .mul(uint(2))
                    .div(block_height.clone())
                    .mul(block_height.clone()),
            );
            let half_height = to_const(None, block_height.div(uint(2)));
            let idx = to_assignable(join(
                Type::UVec2,
                vec![
                    index.modulo(half_height.clone()),
                    second(index, block_height, &half_height),
                ],
            ));
            block(
                vec![
                    idx.x().add_assign(block_offset.clone()),
                    idx.y().add_assign(block_offset),
                ],
                idx,
            )
        },
    )
}

/// `getBitonicFlipIndices( index, blockHeight )`: the two elements invocation
/// `index` compares in a flip, where the first of a block meets the last, the
/// second the one before it, and so on.
pub fn get_bitonic_flip_indices(
    index: impl Into<NodeRef>,
    block_height: impl Into<NodeRef>,
) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            indices(|index, block_height, half_height| {
                block_height
                    .sub(index.modulo(half_height.clone()))
                    .sub(uint(1))
            })
        })
    });
    call(&def, vec![index.into(), block_height.into()])
}

/// `getBitonicDisperseIndices( index, swapSpan )`: the two elements
/// invocation `index` compares in a disperse, half a span apart.
pub fn get_bitonic_disperse_indices(
    index: impl Into<NodeRef>,
    swap_span: impl Into<NodeRef>,
) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            indices(|index, _, half_height| {
                index.modulo(half_height.clone()).add(half_height.clone())
            })
        })
    });
    call(&def, vec![index.into(), swap_span.into()])
}

/// Which of the two buffers holds the current order: `readBufferName`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReadBuffer {
    Data,
    Temp,
}

/// `{ 'Data': …, 'Temp': … }`: one kernel for each buffer it can start from.
struct ByReadBuffer {
    data: Rc<ComputeFlow>,
    temp: Rc<ComputeFlow>,
}

impl ByReadBuffer {
    fn get(&self, read: ReadBuffer) -> Rc<ComputeFlow> {
        match read {
            ReadBuffer::Data => self.data.clone(),
            ReadBuffer::Temp => self.temp.clone(),
        }
    }
}

/// `new BitonicSort( dataBuffer, { workgroupSize } )`.
///
/// ```no_run
/// use three_rs::addons::gpgpu::BitonicSort;
/// use three_rs::nodes::{tsl::storage_data, Type};
/// use three_rs::{Renderer, RendererParameters};
///
/// let mut renderer = Renderer::new(RendererParameters::default())?;
/// let data = storage_data(&[7, 4, 2, 5, 1, 0, 6, 3], Type::U32);
/// let mut sort = BitonicSort::new(&data, 64);
/// sort.compute(&mut renderer)?;
/// # Ok::<(), three_rs::Error>(())
/// ```
pub struct BitonicSort {
    data_buffer: StorageArray,
    count: u32,
    /// The invocations of each swap: one for every pair of elements.
    dispatch_size: u32,
    workgroup_size: u32,
    local_storage: WorkgroupArray,
    temp_buffer: StorageArray,
    info_storage: StorageArray,
    swap_op_count: u32,
    step_count: u32,
    read_buffer: ReadBuffer,

    flip_global_nodes: ByReadBuffer,
    disperse_global_nodes: ByReadBuffer,
    swap_local_fn: Rc<ComputeFlow>,
    disperse_local_nodes: ByReadBuffer,
    set_algo_fn: Rc<ComputeFlow>,
    align_fn: Rc<ComputeFlow>,
    reset_fn: Rc<ComputeFlow>,

    current_dispatch: u32,
    global_ops_remaining: u32,
    global_ops_in_span: u32,
}

impl BitonicSort {
    /// A sort of `data_buffer`, ascending, `workgroup_size` invocations to a
    /// workgroup (three's default is 64; never more than there are pairs).
    ///
    /// The kernels are built on their first dispatch.
    ///
    /// # Panics
    ///
    /// If `data_buffer` does not hold a power of two of scalars, at least two,
    /// or `workgroup_size` is not a power of two. Three takes either and then
    /// sorts wrongly.
    pub fn new(data_buffer: &StorageArray, workgroup_size: u32) -> Self {
        let element_ty = data_buffer.element_ty();
        let count = u32::try_from(data_buffer.count()).unwrap_or(0);
        assert!(
            count >= 2 && count.is_power_of_two(),
            "three-rs: BitonicSort sorts a power of two of elements, not {}",
            data_buffer.count()
        );
        assert!(
            workgroup_size.is_power_of_two(),
            "three-rs: BitonicSort's workgroupSize is a power of two, not {workgroup_size}"
        );
        assert!(
            element_ty.components() == 1,
            "three-rs: BitonicSort sorts scalars, not {element_ty:?}"
        );

        let dispatch_size = count / 2;
        let workgroup_size = dispatch_size.min(workgroup_size);

        let sort = Kernels {
            data_buffer,
            temp_buffer: &instanced_array(count as usize, element_ty).set_name("TempStorage"),
            info_storage: &storage_data(&[step_type::SWAP_LOCAL, 2, 2], Type::U32)
                .set_name("BitonicSortInfo"),
            local_storage: &workgroup_array(element_ty, workgroup_size as usize * 2),
            count,
            dispatch_size,
            workgroup_size,
        };
        let (data, temp) = (sort.data_buffer, sort.temp_buffer);

        Self {
            data_buffer: data.clone(),
            count,
            dispatch_size,
            workgroup_size,
            local_storage: sort.local_storage.clone(),
            temp_buffer: temp.clone(),
            info_storage: sort.info_storage.clone(),
            swap_op_count: swap_op_count(count),
            step_count: step_count(count, workgroup_size),
            read_buffer: ReadBuffer::Data,
            flip_global_nodes: ByReadBuffer {
                data: sort.flip_global(data, temp),
                temp: sort.flip_global(temp, data),
            },
            disperse_global_nodes: ByReadBuffer {
                data: sort.disperse_global(data, temp),
                temp: sort.disperse_global(temp, data),
            },
            swap_local_fn: sort.swap_local(),
            disperse_local_nodes: ByReadBuffer {
                data: sort.disperse_local(data),
                temp: sort.disperse_local(temp),
            },
            set_algo_fn: sort.set_algo(),
            align_fn: sort.align(),
            reset_fn: sort.reset(),
            current_dispatch: 0,
            global_ops_remaining: 0,
            global_ops_in_span: 0,
        }
    }

    /// The buffer that is sorted.
    pub fn data_buffer(&self) -> &StorageArray {
        &self.data_buffer
    }

    /// The number of elements sorted.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// The invocations of each swap, `count / 2`.
    pub fn dispatch_size(&self) -> u32 {
        self.dispatch_size
    }

    /// The workgroup size, `min( count / 2, workgroupSize )`.
    pub fn workgroup_size(&self) -> u32 {
        self.workgroup_size
    }

    /// `localStorage`: the elements a workgroup sorts among themselves.
    pub fn local_storage(&self) -> &WorkgroupArray {
        &self.local_storage
    }

    /// `tempBuffer`: where a global swap writes when it reads the data.
    pub fn temp_buffer(&self) -> &StorageArray {
        &self.temp_buffer
    }

    /// `infoStorage`: the [`step_type`] of the *next* step, the span it swaps
    /// over and the widest span so far, three `u32`s the kernels keep.
    pub fn info_storage(&self) -> &StorageArray {
        &self.info_storage
    }

    /// `swapOpCount`: the flips and disperses of a whole sort.
    pub fn swap_op_count(&self) -> u32 {
        self.swap_op_count
    }

    /// `stepCount`: the [`compute_step`](Self::compute_step)s of a whole sort.
    /// The local ones do many swaps at once, so it is fewer than
    /// [`swap_op_count`](Self::swap_op_count).
    pub fn step_count(&self) -> u32 {
        self.step_count
    }

    /// Every kernel: the local sort, the global flips and disperses and the
    /// local disperses (each from the data, then from the temporary buffer),
    /// the one that picks the next step, the final copy, and the reset.
    pub fn kernels(&self) -> [&ComputeFlow; 10] {
        [
            &self.swap_local_fn,
            &self.flip_global_nodes.data,
            &self.flip_global_nodes.temp,
            &self.disperse_global_nodes.data,
            &self.disperse_global_nodes.temp,
            &self.disperse_local_nodes.data,
            &self.disperse_local_nodes.temp,
            &self.set_algo_fn,
            &self.align_fn,
            &self.reset_fn,
        ]
    }

    /// `computeStep( renderer )`: the next step of the sort. After
    /// [`step_count`](Self::step_count) of them the data is sorted and the
    /// next step starts over.
    ///
    /// Until then the order so far can be in [`temp_buffer`](Self::temp_buffer)
    /// instead of the data.
    pub fn compute_step(&mut self, renderer: &mut Renderer) -> Result<(), Error> {
        for node in self.step_nodes() {
            renderer.compute(&node)?;
        }
        Ok(())
    }

    /// `_getStepNodes()`: the kernels of the next step in dispatch order. The
    /// sort moves past the step.
    fn step_nodes(&mut self) -> Vec<Rc<ComputeFlow>> {
        let mut nodes = Vec::with_capacity(3);

        if self.current_dispatch == 0 {
            // Swap local only runs once
            nodes.push(self.swap_local_fn.clone());
            self.global_ops_remaining = 1;
            self.global_ops_in_span = 1;
        } else if self.global_ops_remaining > 0 {
            let by_buffer = if self.global_ops_remaining == self.global_ops_in_span {
                &self.flip_global_nodes
            } else {
                &self.disperse_global_nodes
            };
            nodes.push(by_buffer.get(self.read_buffer));
            self.read_buffer = match self.read_buffer {
                ReadBuffer::Data => ReadBuffer::Temp,
                ReadBuffer::Temp => ReadBuffer::Data,
            };
            self.global_ops_remaining -= 1;
        } else {
            // Then run local disperses when we've finished all global swaps
            nodes.push(self.disperse_local_nodes.get(self.read_buffer));
            self.global_ops_in_span += 1;
            self.global_ops_remaining = self.global_ops_in_span;
        }

        self.current_dispatch += 1;

        if self.current_dispatch == self.step_count {
            // If our last swap only addressed the temp buffer, then re-align it
            // with the data buffer: the sort is in place.
            if self.read_buffer == ReadBuffer::Temp {
                nodes.push(self.align_fn.clone());
                self.read_buffer = ReadBuffer::Data;
            }
            // Just reset the algorithm information
            nodes.push(self.reset_fn.clone());
            self.current_dispatch = 0;
            self.global_ops_remaining = 0;
            self.global_ops_in_span = 0;
        } else {
            // Otherwise, determine what next swap span is
            nodes.push(self.set_algo_fn.clone());
        }

        nodes
    }

    /// `compute( renderer )`: a whole sort, from the first step.
    ///
    /// Three hands each step's kernels to one compute pass; here each kernel is
    /// a pass of its own, in the same order.
    ///
    /// One difference: when [`compute_step`](Self::compute_step) has left a
    /// sort half done, its order is copied back and the step information reset
    /// first. Three resets its counters only, so the kernels carry on from the
    /// old span and the result is not sorted.
    pub fn compute(&mut self, renderer: &mut Renderer) -> Result<(), Error> {
        if self.current_dispatch != 0 {
            if self.read_buffer == ReadBuffer::Temp {
                renderer.compute(&self.align_fn)?;
                self.read_buffer = ReadBuffer::Data;
            }
            renderer.compute(&self.reset_fn)?;
        }

        self.global_ops_remaining = 0;
        self.global_ops_in_span = 0;
        self.current_dispatch = 0;

        for _ in 0..self.step_count {
            self.compute_step(renderer)?;
        }
        Ok(())
    }
}

/// `_getSwapOpCount()`
fn swap_op_count(count: u32) -> u32 {
    let n = count.ilog2();
    n * (n + 1) / 2
}

/// `_getStepCount()`
fn step_count(count: u32, workgroup_size: u32) -> u32 {
    let num_global_flips = count.ilog2() - (workgroup_size * 2).ilog2();
    // One for the initial sort over all local elements, then for each span its
    // flip, the global disperses after it, and the local disperse.
    1 + (0..num_global_flips)
        .map(|num_global_disperses| 1 + num_global_disperses + 1)
        .sum::<u32>()
}

/// What the `_get…()` builders read from `this`.
struct Kernels<'a> {
    data_buffer: &'a StorageArray,
    temp_buffer: &'a StorageArray,
    info_storage: &'a StorageArray,
    local_storage: &'a WorkgroupArray,
    count: u32,
    dispatch_size: u32,
    workgroup_size: u32,
}

/// `.compute( count, [ workgroupSize ] ).setName( name )`
fn kernel(body: Vec<NodeRef>, count: u32, workgroup_size: u32, name: &str) -> Rc<ComputeFlow> {
    let mut flow = ComputeFlow::new(body, count as usize);
    flow.workgroup_size = [workgroup_size, 1, 1];
    flow.name = Some(format!("Bitonic Sort / {name}"));
    Rc::new(flow)
}

impl Kernels<'_> {
    /// `_globalCompareAndSwapTSL( … )`
    fn global_compare_and_swap(
        idx: &NodeRef,
        data_buffer: &StorageArray,
        temp_buffer: &StorageArray,
    ) -> Vec<NodeRef> {
        let data1 = || data_buffer.element(idx.x());
        let data2 = || data_buffer.element(idx.y());
        vec![
            temp_buffer
                .element(idx.x())
                .assign(min_of(data1(), data2())),
            temp_buffer.element(idx.y()).assign(max(data1(), data2())),
        ]
    }

    /// `_localCompareAndSwapTSL( … )`
    fn local_compare_and_swap(&self, idx: &NodeRef) -> Vec<NodeRef> {
        let local = self.local_storage;
        let data1 = to_var(None, local.element(idx.x()));
        let data2 = to_var(None, local.element(idx.y()));
        vec![
            data1.clone(),
            data2.clone(),
            local
                .element(idx.x())
                .assign(min_of(data1.clone(), data2.clone())),
            local.element(idx.y()).assign(max(data1, data2)),
        ]
    }

    /// `_getDisperseGlobal( readBuffer, writeBuffer )`
    fn disperse_global(&self, read: &StorageArray, write: &StorageArray) -> Rc<ComputeFlow> {
        let current_swap_span = self.info_storage.element(uint(1));
        let idx = to_const(
            None,
            get_bitonic_disperse_indices(instance_index(), current_swap_span),
        );
        kernel(
            Self::global_compare_and_swap(&idx, read, write),
            self.dispatch_size,
            self.workgroup_size,
            "Global Disperse",
        )
    }

    /// `_getFlipGlobal( readBuffer, writeBuffer )`
    fn flip_global(&self, read: &StorageArray, write: &StorageArray) -> Rc<ComputeFlow> {
        let current_swap_span = self.info_storage.element(uint(1));
        let idx = to_const(
            None,
            get_bitonic_flip_indices(instance_index(), current_swap_span),
        );
        kernel(
            Self::global_compare_and_swap(&idx, read, write),
            self.dispatch_size,
            self.workgroup_size,
            "Global Flip",
        )
    }

    /// The kernel both local sorts are: load a workgroup's elements, run
    /// `swaps` on them, store them back.
    fn local(&self, buffer: &StorageArray, swaps: Vec<NodeRef>, name: &str) -> Rc<ComputeFlow> {
        let local = self.local_storage;
        // Get ids of indices needed to populate workgroup local buffer.
        // Use to_var() to prevent these values from being recalculated multiple times.
        let local_offset = to_var(
            None,
            uint(self.workgroup_size)
                .mul(uint(2))
                .mul(workgroup_id().x()),
        );
        let local_ids = [
            to_const(None, invocation_local_index().mul(uint(2))),
            to_const(None, invocation_local_index().mul(uint(2)).add(uint(1))),
        ];
        let global = |id: &NodeRef| buffer.element(local_offset.add(id.clone()));

        let mut body = vec![local_offset.clone()];
        for id in &local_ids {
            body.push(local.element(id.clone()).assign(global(id)));
        }
        // Ensure that all local data has been populated
        body.push(workgroup_barrier());
        body.extend(swaps);
        // Ensure that all invocations have swapped their own regions of data
        body.push(workgroup_barrier());
        for id in &local_ids {
            body.push(global(id).assign(local.element(id.clone())));
        }
        kernel(body, self.dispatch_size, self.workgroup_size, name)
    }

    /// The disperses from `local_block_height` down to pairs, which both local
    /// kernels run in workgroup memory.
    fn local_disperses(&self, local_block_height: &NodeRef) -> NodeRef {
        loop_options_update(
            "i",
            Type::U32,
            local_block_height.clone(),
            uint(1),
            ">",
            ">>= 1",
            |_| {
                let disperse_idx = to_const(
                    None,
                    get_bitonic_disperse_indices(
                        invocation_local_index(),
                        local_block_height.clone(),
                    ),
                );
                // Ensure that last dispatch op executed
                let mut body = vec![workgroup_barrier()];
                body.extend(self.local_compare_and_swap(&disperse_idx));
                body.push(local_block_height.div_assign(uint(2)));
                body
            },
        )
    }

    /// `_getSwapLocal()`: the whole sort of each `workgroupSize * 2` elements.
    fn swap_local(&self) -> Rc<ComputeFlow> {
        // SWAP_LOCAL will always be first pass, so we start with known block
        // height of 2
        let flip_block_height = to_assignable(uint(2));

        let flips = loop_options_update(
            "i",
            Type::U32,
            uint(2),
            uint(self.workgroup_size * 2),
            "<=",
            "<<= 1",
            |_| {
                let flip_idx = to_const(
                    None,
                    get_bitonic_flip_indices(invocation_local_index(), flip_block_height.clone()),
                );
                let local_block_height = to_assignable(flip_block_height.div(uint(2)));

                // Ensure that last dispatch block executed
                let mut body = vec![workgroup_barrier()];
                body.extend(self.local_compare_and_swap(&flip_idx));
                body.push(local_block_height.clone());
                body.push(self.local_disperses(&local_block_height));
                // flipBlockHeight *= 2;
                body.push(flip_block_height.assign(flip_block_height.shift_left(uint(1))));
                body
            },
        );

        self.local(
            self.data_buffer,
            vec![flip_block_height, flips],
            "Local Sort",
        )
    }

    /// `_getDisperseLocal( readWriteBuffer )`
    fn disperse_local(&self, read_write: &StorageArray) -> Rc<ComputeFlow> {
        let local_block_height = to_assignable(uint(self.workgroup_size * 2));
        let disperses = self.local_disperses(&local_block_height);
        self.local(
            read_write,
            vec![local_block_height, disperses],
            "Local Disperse",
        )
    }

    /// `_getResetFn()`
    fn reset(&self) -> Rc<ComputeFlow> {
        let info = self.info_storage;
        kernel(
            vec![
                info.element(uint(0)).assign(uint(step_type::SWAP_LOCAL)),
                info.element(uint(1)).assign(uint(2)),
                info.element(uint(2)).assign(uint(2)),
            ],
            1,
            64,
            "Reset",
        )
    }

    /// `_getAlignFn()`: copies the state of the last global swap to the data.
    fn align(&self) -> Rc<ComputeFlow> {
        let index = instance_index;
        kernel(
            vec![self
                .data_buffer
                .element(index())
                .assign(self.temp_buffer.element(index()))],
            self.count,
            self.workgroup_size,
            "Copy Result",
        )
    }

    /// `_getSetAlgoFn()`: what the next step is, and over which span.
    fn set_algo(&self) -> Rc<ComputeFlow> {
        let current_algo = self.info_storage.element(uint(0));
        let current_swap_span = self.info_storage.element(uint(1));
        let max_swap_span = self.info_storage.element(uint(2));

        let flip_over = |next_highest_swap_span: NodeRef| {
            vec![
                current_algo.assign(uint(step_type::FLIP_GLOBAL)),
                current_swap_span.assign(next_highest_swap_span.clone()),
                max_swap_span.assign(next_highest_swap_span),
            ]
        };

        let next_swap_span = to_const(None, current_swap_span.div(uint(2)));
        let next_algo = next_swap_span
            .less_than_equal(uint(self.workgroup_size * 2))
            .select(
                float(f64::from(step_type::DISPERSE_LOCAL)),
                float(f64::from(step_type::DISPERSE_GLOBAL)),
            )
            .uniform_flow();

        kernel(
            vec![if_else(
                current_algo.equal(uint(step_type::SWAP_LOCAL)),
                flip_over(uint(self.workgroup_size * 4)),
                vec![if_else(
                    current_algo.equal(uint(step_type::DISPERSE_LOCAL)),
                    flip_over(to_const(None, max_swap_span.mul(uint(2)))),
                    vec![
                        current_algo.assign(next_algo.to_uint()),
                        current_swap_span.assign(next_swap_span),
                    ],
                )],
            )],
            1,
            64,
            "Advance Step",
        )
    }
}
