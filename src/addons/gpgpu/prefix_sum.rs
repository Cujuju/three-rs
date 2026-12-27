//! Port of `three.js/examples/jsm/gpgpu/PrefixSum.js` at r188: the running sum
//! of a storage buffer.
//!
//! With subgroups it is a reduce-then-scan, after b0nes164's `rts.wgsl`. One
//! kernel sums each workgroup's share of the data, a second turns those sums
//! into running sums, and a third sums within each workgroup and adds what
//! came before it. Without them one invocation adds up everything.
//!
//! `tests/nodes_prefix_sum_wgsl.rs` checks every kernel against three's own
//! WGSL and `tests/prefix_sum_frames.rs` the sums.

use std::rc::Rc;

use crate::nodes::tsl::{
    array, dot, float, if_else, if_then, instanced_array, int, invocation_local_index,
    invocation_subgroup_index, join, loop_options, loop_options_update, subgroup_add,
    subgroup_broadcast, subgroup_inclusive_add, subgroup_index, subgroup_shuffle, subgroup_size,
    to_assignable, to_const, to_var, uint, workgroup_array, workgroup_barrier, workgroup_id,
    StorageArray, WorkgroupArray,
};
use crate::nodes::{ComputeFlow, NodeRef, Type};
use crate::renderer::SUBGROUP_FEATURES;
use crate::{Error, Renderer};

/// The `options` of `new PrefixSum( inputAttribute, options )`.
#[derive(Clone)]
pub struct PrefixSumOptions {
    /// Where the sums go, an array like the input but not the input itself.
    /// `None` is a new one.
    pub output: Option<StorageArray>,
    /// `true`: element `i` of the output is the sum of elements `0..=i`.
    /// `false`: of `0..i`, so the first is zero and the total is not there.
    pub is_inclusive: bool,
    /// The `vec4`s each invocation reads.
    pub work_per_invocation: u32,
    /// The invocations in a workgroup. A power of two no smaller than the
    /// device's subgroups.
    pub workgroup_size: u32,
}

impl Default for PrefixSumOptions {
    fn default() -> Self {
        Self {
            output: None,
            is_inclusive: true,
            work_per_invocation: 4,
            workgroup_size: 64,
        }
    }
}

/// The kernels of the sum with subgroups.
struct SubgroupKernels {
    data_buffer: StorageArray,
    output_buffer: StorageArray,
    reduce_fn: Rc<ComputeFlow>,
    spine_scan_short_fn: Rc<ComputeFlow>,
    spine_scan_long_fn: Rc<ComputeFlow>,
    downsweep_fn: Rc<ComputeFlow>,
}

/// `new PrefixSum( inputAttribute, options )`.
///
/// ```no_run
/// use three_rs::addons::gpgpu::{PrefixSum, PrefixSumOptions};
/// use three_rs::nodes::{tsl::storage_data, Type};
/// use three_rs::{Renderer, RendererParameters};
///
/// let mut renderer = Renderer::new(RendererParameters::default())?;
/// let data = storage_data(&[3, 1, 4, 1, 5, 9, 2, 6], Type::U32);
/// let sum = PrefixSum::new(&data, PrefixSumOptions::default());
/// sum.compute(&mut renderer)?;
/// // 3, 4, 8, 9, 14, 23, 25, 31
/// let sums = sum.output();
/// # Ok::<(), three_rs::Error>(())
/// ```
///
/// Each workgroup's share is added up as `f32`s, as three's `dot()` makes it,
/// so an integer sum is exact as long as what one invocation adds, 16 elements
/// with the default options, stays under 2^24.
pub struct PrefixSum {
    count: u32,
    is_inclusive: bool,
    workgroup_size: u32,
    num_workgroups: u32,
    unvectorized_data_buffer: StorageArray,
    unvectorized_output_buffer: StorageArray,
    reduction_buffer: StorageArray,
    single_thread_prefix_fn: Rc<ComputeFlow>,
    subgroup_kernels: Option<SubgroupKernels>,
}

impl PrefixSum {
    /// The sum of `input`, an array of `u32`, `i32` or `f32`.
    ///
    /// The kernels are built on their first dispatch.
    ///
    /// A length that is not a multiple of four is summed without subgroups.
    /// Three reads the buffer as `vec4`s there too, and the last, partial one
    /// is outside the array the shader sees.
    ///
    /// # Panics
    ///
    /// If `input` is empty or not of scalars, if the output is not like it or
    /// is the input itself, or if an option is zero or the workgroup size not
    /// a power of two.
    pub fn new(input: &StorageArray, options: PrefixSumOptions) -> Self {
        let ty = input.element_ty();
        let count = u32::try_from(input.count()).unwrap_or(0);
        assert!(count > 0, "three-rs: PrefixSum of an empty array");
        let vec_type = match ty {
            Type::U32 => Type::UVec4,
            Type::I32 => Type::IVec4,
            Type::F32 => Type::Vec4,
            _ => panic!("three-rs: PrefixSum sums scalars, not {ty:?}"),
        };
        assert!(
            options.work_per_invocation > 0 && options.workgroup_size.is_power_of_two(),
            "three-rs: PrefixSum's workgroupSize is a power of two and its workPerInvocation not zero"
        );
        let output = options
            .output
            .unwrap_or_else(|| instanced_array(count as usize, ty));
        assert!(
            output.element_ty() == ty && output.count() == input.count(),
            "three-rs: PrefixSum's output is {count} of {ty:?}, like its input"
        );

        // A kernel would bind one buffer twice, which WebGPU refuses.
        assert!(
            output.id() != input.id(),
            "three-rs: PrefixSum does not sum in place"
        );

        let partition_size = options.workgroup_size * options.work_per_invocation * 4;
        let num_workgroups = count.div_ceil(partition_size);

        // `storage( attribute, type, count ).setName( … )`: nodes of the sum's
        // own over the buffers it was given.
        let view = |array: &StorageArray, name| array.view(ty, count as usize).set_name(name);
        let unvectorized_data_buffer = view(input, "PrefixSumInput");
        let unvectorized_output_buffer = view(&output, "PrefixSumOutput");
        let reduction_buffer =
            instanced_array(num_workgroups as usize, ty).set_name("PrefixSumReduction");

        let single_thread_prefix_fn = single_thread_prefix(
            &unvectorized_data_buffer,
            &unvectorized_output_buffer,
            count,
            options.is_inclusive,
        );

        let subgroup_kernels = count.is_multiple_of(4).then(|| {
            let vec_count = count / 4;
            let data_buffer = input
                .view(vec_type, vec_count as usize)
                .set_name("PrefixSumInputVec");
            let kernels = Kernels {
                ty,
                vec_type,
                data_buffer: &data_buffer,
                unvectorized_output_buffer: &unvectorized_output_buffer,
                reduction_buffer: &reduction_buffer,
                count,
                vec_count,
                is_inclusive: options.is_inclusive,
                work_per_invocation: options.work_per_invocation,
                workgroup_size: options.workgroup_size,
                partition_size,
                num_workgroups,
                nodes: UtilityNodes::new(ty, options.workgroup_size, options.work_per_invocation),
            };
            SubgroupKernels {
                reduce_fn: kernels.reduce(),
                spine_scan_short_fn: kernels.spine_scan_short(),
                spine_scan_long_fn: kernels.spine_scan_long(),
                downsweep_fn: kernels.downsweep(),
                output_buffer: output
                    .view(vec_type, vec_count as usize)
                    .set_name("PrefixSumOutputVec"),
                data_buffer,
            }
        });

        Self {
            count,
            is_inclusive: options.is_inclusive,
            workgroup_size: options.workgroup_size,
            num_workgroups,
            unvectorized_data_buffer,
            unvectorized_output_buffer,
            reduction_buffer,
            single_thread_prefix_fn,
            subgroup_kernels,
        }
    }

    /// The number of elements summed.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// `isInclusive`: see [`PrefixSumOptions::is_inclusive`].
    pub fn is_inclusive(&self) -> bool {
        self.is_inclusive
    }

    /// `workgroupSize`
    pub fn workgroup_size(&self) -> u32 {
        self.workgroup_size
    }

    /// `numWorkgroups`: how many the reduction and the downsweep dispatch.
    pub fn num_workgroups(&self) -> u32 {
        self.num_workgroups
    }

    /// `unvectorizedDataBuffer`: the input.
    pub fn input(&self) -> &StorageArray {
        &self.unvectorized_data_buffer
    }

    /// `unvectorizedOutputBuffer`: the sums.
    pub fn output(&self) -> &StorageArray {
        &self.unvectorized_output_buffer
    }

    /// `dataBuffer`: the input as `vec4`s. `None` if its length is not a
    /// multiple of four.
    pub fn input_vec(&self) -> Option<&StorageArray> {
        self.subgroup_kernels.as_ref().map(|k| &k.data_buffer)
    }

    /// `outputBuffer`: the sums as `vec4`s. `None` if their number is not a
    /// multiple of four.
    pub fn output_vec(&self) -> Option<&StorageArray> {
        self.subgroup_kernels.as_ref().map(|k| &k.output_buffer)
    }

    /// `reductionBuffer`: the running sums of the workgroups' shares, after a
    /// sum with subgroups.
    pub fn reduction(&self) -> &StorageArray {
        &self.reduction_buffer
    }

    /// Every kernel: the sum without subgroups and then, if the length is a
    /// multiple of four, the reduction, the short and the long scan of it, and
    /// the downsweep.
    pub fn kernels(&self) -> Vec<&ComputeFlow> {
        let mut kernels = vec![&*self.single_thread_prefix_fn];
        if let Some(k) = &self.subgroup_kernels {
            kernels.extend([
                &*k.reduce_fn,
                &*k.spine_scan_short_fn,
                &*k.spine_scan_long_fn,
                &*k.downsweep_fn,
            ]);
        }
        kernels
    }

    /// `compute( renderer )`: the sum, with subgroups if the device has them
    /// and says how small they get.
    pub fn compute(&self, renderer: &mut Renderer) -> Result<(), Error> {
        let subgroup_min_size = if renderer.features().contains(SUBGROUP_FEATURES) {
            renderer.adapter_info().subgroup_min_size
        } else {
            0
        };
        match &self.subgroup_kernels {
            Some(kernels) if subgroup_min_size > 0 => {
                renderer.compute(&kernels.reduce_fn)?;
                renderer.compute(if self.num_workgroups <= subgroup_min_size {
                    &kernels.spine_scan_short_fn
                } else {
                    &kernels.spine_scan_long_fn
                })?;
                renderer.compute(&kernels.downsweep_fn)
            }
            _ => renderer.compute(&self.single_thread_prefix_fn),
        }
    }
}

/// `scalarNode( value )`
fn scalar(ty: Type, value: u32) -> NodeRef {
    match ty {
        Type::U32 => uint(value),
        Type::I32 => int(i64::from(value)),
        _ => float(f64::from(value)),
    }
}

/// `.compute( count, [ workgroupSize ] ).setName( name )`
fn kernel(body: Vec<NodeRef>, count: u32, workgroup_size: u32, name: &str) -> Rc<ComputeFlow> {
    let mut flow = ComputeFlow::new(body, count as usize);
    flow.workgroup_size = [workgroup_size, 1, 1];
    flow.name = Some(format!("Prefix Sum / {name}"));
    Rc::new(flow)
}

/// `_getSingleThreadPrefixFn()`
fn single_thread_prefix(
    data: &StorageArray,
    output: &StorageArray,
    count: u32,
    is_inclusive: bool,
) -> Rc<ComputeFlow> {
    let sum = to_var(Some("sum"), scalar(data.element_ty(), 0));
    let sums = loop_options("i", Type::U32, uint(0), uint(count), "<", |i| {
        let add = sum.add_assign(data.element(i.clone()));
        let write = output.element(i.clone()).assign(sum.clone());
        if is_inclusive {
            vec![add, write]
        } else {
            vec![write, add]
        }
    });
    kernel(vec![sum, sums], 1, 64, "Single Thread")
}

/// `_utilityNodes`
struct UtilityNodes {
    subgroup_reduction_array: WorkgroupArray,
    workgroup_offset: NodeRef,
    subgroup_offset: NodeRef,
    unvectorized_subgroup_offset: NodeRef,
    subgroup_size_log: NodeRef,
    spine_size: NodeRef,
    subgroup_aligned_size: NodeRef,
}

impl UtilityNodes {
    fn new(ty: Type, workgroup_size: u32, work_per_invocation: u32) -> Self {
        let subgroup_start = |work: u32| subgroup_index().mul(subgroup_size()).mul(uint(work));
        let subgroup_size_log = subgroup_size()
            .count_trailing_zeros()
            .to_var("subgroupSizeLog");
        let spine_size = uint(workgroup_size)
            .shift_right(subgroup_size_log.clone())
            .to_var("spineSize");
        let spine_size_log = spine_size.count_trailing_zeros().to_var("spineSizeLog");
        Self {
            // A subgroup has at least four invocations.
            subgroup_reduction_array: workgroup_array(ty, workgroup_size.div_ceil(4) as usize),
            workgroup_offset: workgroup_id()
                .x()
                .mul(uint(workgroup_size).mul(uint(work_per_invocation)))
                .to_var("workgroupOffset"),
            subgroup_offset: subgroup_start(work_per_invocation).to_var("subgroupOffset"),
            unvectorized_subgroup_offset: subgroup_start(work_per_invocation * 4)
                .to_var("unvectorizedSubgroupOffset"),
            // The spine's size, up to a power of the subgroup's.
            subgroup_aligned_size: uint(1)
                .shift_left(
                    spine_size_log
                        .add(subgroup_size_log.clone())
                        .sub(uint(1))
                        .div(subgroup_size_log.clone())
                        .mul(subgroup_size_log.clone()),
                )
                .to_var("subgroupAlignedSize"),
            subgroup_size_log,
            spine_size,
        }
    }
}

/// What the `_get…Fn()` builders read from `this`.
struct Kernels<'a> {
    ty: Type,
    vec_type: Type,
    data_buffer: &'a StorageArray,
    unvectorized_output_buffer: &'a StorageArray,
    reduction_buffer: &'a StorageArray,
    count: u32,
    vec_count: u32,
    is_inclusive: bool,
    work_per_invocation: u32,
    workgroup_size: u32,
    partition_size: u32,
    num_workgroups: u32,
    nodes: UtilityNodes,
}

impl Kernels<'_> {
    fn scalar(&self, value: u32) -> NodeRef {
        scalar(self.ty, value)
    }

    /// `vectorNode( value )`
    fn vector(&self, value: u32) -> NodeRef {
        join(self.vec_type, vec![self.scalar(value); 4])
    }

    /// `_subgroupAlignedSizeBlock( … )`
    fn subgroup_aligned_size_block(&self, body: impl FnOnce(&NodeRef) -> Vec<NodeRef>) -> NodeRef {
        loop_options_update(
            "j",
            Type::U32,
            subgroup_size(),
            self.nodes.subgroup_aligned_size.clone(),
            "<=",
            "<<= subgroupSizeLog",
            body,
        )
    }

    /// `_workPerInvocationLoop( callback )`
    fn work_per_invocation_loop(&self, body: impl FnOnce(&NodeRef) -> Vec<NodeRef>) -> NodeRef {
        loop_options(
            "currentSubgroupInBlock",
            Type::U32,
            uint(0),
            uint(self.work_per_invocation),
            "<",
            body,
        )
    }

    /// `_workPerInvocationBlock( workgroupCallback, lastWorkgroupCallback )`:
    /// only the last workgroup can reach past the data.
    fn work_per_invocation_block(
        &self,
        workgroup: impl FnOnce(&NodeRef) -> Vec<NodeRef>,
        last_workgroup: impl FnOnce(&NodeRef) -> Vec<NodeRef>,
    ) -> [NodeRef; 2] {
        let last = || uint(self.num_workgroups).sub(uint(1));
        [
            if_then(
                workgroup_id().x().less_than(last()),
                vec![self.work_per_invocation_loop(workgroup)],
            ),
            if_then(
                workgroup_id().x().equal(last()),
                vec![self.work_per_invocation_loop(last_workgroup)],
            ),
        ]
    }

    /// `_getReduceFn()`
    fn reduce(&self) -> Rc<ComputeFlow> {
        let UtilityNodes {
            subgroup_reduction_array,
            workgroup_offset,
            subgroup_offset,
            subgroup_size_log,
            spine_size,
            ..
        } = &self.nodes;
        let local = invocation_local_index();

        let thread_subgroup_offset = subgroup_offset
            .add(invocation_subgroup_index())
            .to_var("threadSubgroupOffset");
        let start_thread_base = thread_subgroup_offset
            .add(workgroup_offset.clone())
            .to_var("startThreadBase");
        let start_thread = start_thread_base.to_var("startThread");
        let subgroup_reduction = to_assignable(self.scalar(0));

        let reduction = self.work_per_invocation_block(
            |_| {
                let val = self.data_buffer.element(start_thread.clone());
                vec![
                    subgroup_reduction.add_assign(dot(self.vector(1), val)),
                    start_thread.add_assign(subgroup_size()),
                ]
            },
            |_| {
                let val = start_thread
                    .less_than(uint(self.vec_count))
                    .select(
                        self.data_buffer.element(start_thread.clone()),
                        self.vector(0),
                    )
                    .uniform_flow();
                vec![
                    subgroup_reduction.add_assign(dot(val, self.vector(1))),
                    start_thread.add_assign(subgroup_size()),
                ]
            },
        );

        let offset = to_assignable(uint(0));
        let levels = self.subgroup_aligned_size_block(|_| {
            let index = to_const(
                None,
                local.add(uint(1)).shift_left(offset.clone()).sub(uint(1)),
            );
            let is_valid = index
                .less_than(spine_size.clone())
                .to_var("isValidSubgroupIndex");
            let t = subgroup_add(
                is_valid
                    .select(
                        subgroup_reduction_array.element(index.clone()),
                        self.scalar(0),
                    )
                    .uniform_flow(),
            )
            .to_var("t");
            vec![
                is_valid.clone(),
                t.clone(),
                if_then(
                    is_valid,
                    vec![subgroup_reduction_array.element(index).assign(t)],
                ),
                workgroup_barrier(),
                offset.add_assign(subgroup_size_log.clone()),
            ]
        });

        let mut body = vec![
            thread_subgroup_offset,
            start_thread_base,
            start_thread.clone(),
            subgroup_reduction.clone(),
        ];
        body.extend(reduction);
        body.extend([
            subgroup_reduction.assign(subgroup_add(subgroup_reduction.clone())),
            if_then(
                invocation_subgroup_index().equal(uint(0)),
                vec![subgroup_reduction_array
                    .element(subgroup_index())
                    .assign(subgroup_reduction.clone())],
            ),
            workgroup_barrier(),
            offset.clone(),
            levels,
            if_then(
                local.equal(uint(0)),
                vec![self
                    .reduction_buffer
                    .element(workgroup_id().x())
                    .assign(subgroup_reduction_array.element(spine_size.sub(uint(1))))],
            ),
        ]);
        kernel(
            body,
            self.num_workgroups * self.workgroup_size,
            self.workgroup_size,
            "Reduce",
        )
    }

    /// `_getSpineScanShortFn()`: as many invocations as there are workgroups
    /// to scan, which is no more than one subgroup.
    fn spine_scan_short(&self) -> Rc<ComputeFlow> {
        let reduction = self.reduction_buffer.element(invocation_subgroup_index());
        kernel(
            vec![reduction.assign(subgroup_inclusive_add(reduction.clone()))],
            self.num_workgroups,
            self.num_workgroups,
            "Spine Scan Short",
        )
    }

    /// `_subgroupScanReductionBlock( getIndexOffsetFunction )`: the running
    /// sums of the workgroup array, whatever the subgroup size.
    fn subgroup_scan_reduction_block(
        &self,
        index_offset: impl FnOnce(&NodeRef, &NodeRef) -> NodeRef,
        // `isValidSubgroupIndex` is a `let` where it is read twice.
        shared: bool,
    ) -> Vec<NodeRef> {
        let UtilityNodes {
            subgroup_reduction_array,
            subgroup_size_log,
            spine_size,
            ..
        } = &self.nodes;
        let local = invocation_local_index();
        let offset0 = to_var(None, uint(0));
        let offset1 = to_var(None, uint(0));

        let levels = self.subgroup_aligned_size_block(|j| {
            let is_valid = j.not_equal(subgroup_size());
            let is_valid = if shared {
                to_const(None, is_valid)
            } else {
                is_valid
            };

            let i0 = to_const(
                None,
                local
                    .add(offset0.clone())
                    .shift_left(offset1.clone())
                    .sub(index_offset(&is_valid, &offset0)),
            );
            let pred0 = to_const(None, i0.less_than(spine_size.clone()));
            let t0 = to_var(
                None,
                subgroup_inclusive_add(
                    pred0
                        .select(subgroup_reduction_array.element(i0.clone()), self.scalar(0))
                        .uniform_flow(),
                ),
            );

            let r_shift = to_const(None, j.shift_right(subgroup_size_log.clone()));
            let i1 = to_const(None, local.add(r_shift.clone()));
            let pred1 = to_const(None, i1.less_than(spine_size.clone()));
            // `_maskLowerBits( i1, offset1 )`
            let masked = i1.shift_right(offset1.clone()).shift_left(offset1.clone());
            let t1 = pred1
                .select(
                    subgroup_reduction_array.element(masked.sub(uint(1))),
                    self.scalar(0),
                )
                .uniform_flow();
            let carry = if_then(
                i1.bit_and(j.sub(uint(1)))
                    .greater_than_equal(r_shift.clone()),
                vec![if_then(
                    pred1.and(
                        i1.add(uint(1))
                            .bit_and(r_shift.sub(uint(1)))
                            .not_equal(uint(0)),
                    ),
                    vec![subgroup_reduction_array.element(i1).add_assign(t1)],
                )],
            );

            vec![
                t0.clone(),
                if_then(pred0, vec![subgroup_reduction_array.element(i0).assign(t0)]),
                workgroup_barrier(),
                if_else(is_valid, vec![carry], vec![offset0.add_assign(uint(1))]),
                offset1.add_assign(subgroup_size_log.clone()),
            ]
        });

        vec![
            workgroup_barrier(),
            offset0.clone(),
            offset1.clone(),
            levels,
            workgroup_barrier(),
        ]
    }

    /// `_getSpineScanLongFn()`
    fn spine_scan_long(&self) -> Rc<ComputeFlow> {
        let UtilityNodes {
            subgroup_reduction_array,
            unvectorized_subgroup_offset,
            spine_size,
            ..
        } = &self.nodes;
        let unvectorized_work_per_invocation = self.work_per_invocation * 4;
        let each_work = |body: &dyn Fn(&NodeRef) -> Vec<NodeRef>| {
            loop_options(
                "k",
                Type::U32,
                uint(0),
                uint(unvectorized_work_per_invocation),
                "<",
                body,
            )
        };

        // `_getSpineAlignedSize()`
        let spine_partition_size = uint(self.partition_size).to_var("spinePartitionSize");
        let spine_aligned_size = spine_partition_size
            .add(uint(self.num_workgroups))
            .sub(uint(1))
            .to_var("spineAlignedSize");

        // Read more than once, so a variable. Three's is 16 long whatever
        // `workPerInvocation` is.
        let t_scan = array(vec![
            self.scalar(0);
            unvectorized_work_per_invocation.max(16) as usize
        ]);
        let previous_reduction = self.scalar(0).to_var("previousReduction");
        let s_offset = unvectorized_subgroup_offset
            .add(invocation_subgroup_index())
            .to_var("s_offset");

        // `_getSpineAlignedBlock( … )`
        let blocks = loop_options_update(
            "j",
            Type::U32,
            uint(0),
            spine_aligned_size.clone(),
            "<",
            "+= spinePartitionSize",
            |dev_offset| {
                let reduced_workgroup_index = to_assignable(s_offset.add(dev_offset.clone()));
                let load = each_work(&|k| {
                    vec![
                        if_then(
                            reduced_workgroup_index.less_than(uint(self.num_workgroups)),
                            vec![t_scan.element_node(k.clone()).assign(
                                self.reduction_buffer
                                    .element(reduced_workgroup_index.clone()),
                            )],
                        ),
                        reduced_workgroup_index.add_assign(subgroup_size()),
                    ]
                });

                let prev = self.scalar(0).to_var("prev");
                let scan = loop_options_update(
                    "k",
                    Type::U32,
                    uint(0),
                    uint(unvectorized_work_per_invocation),
                    "<",
                    "+= 1u",
                    |k| {
                        let t_scan_element = t_scan.element_node(k.clone());
                        vec![
                            t_scan_element.assign(
                                subgroup_inclusive_add(t_scan_element.clone()).add(prev.clone()),
                            ),
                            prev.assign(subgroup_shuffle(
                                t_scan_element,
                                subgroup_size().sub(uint(1)),
                            )),
                        ]
                    },
                );

                let last_subgroup_reduction = subgroup_index()
                    .not_equal(uint(0))
                    .select(
                        subgroup_reduction_array.element(subgroup_index().sub(uint(1))),
                        self.scalar(0),
                    )
                    .uniform_flow();
                let new_prev = last_subgroup_reduction.add(previous_reduction.clone());
                let i = to_assignable(s_offset.add(dev_offset.clone()));
                let store = each_work(&|k| {
                    vec![
                        if_then(
                            i.less_than(uint(self.num_workgroups)),
                            vec![self
                                .reduction_buffer
                                .element(i.clone())
                                .assign(t_scan.element_node(k.clone()).add(new_prev.clone()))],
                        ),
                        i.add_assign(subgroup_size()),
                    ]
                });

                let mut body = vec![
                    reduced_workgroup_index.clone(),
                    load,
                    prev.clone(),
                    scan,
                    if_then(
                        invocation_subgroup_index().equal(subgroup_size().sub(uint(1))),
                        vec![subgroup_reduction_array
                            .element(subgroup_index())
                            .assign(prev)],
                    ),
                ];
                body.extend(self.subgroup_scan_reduction_block(
                    |is_valid, _| is_valid.select(uint(1), uint(0)).uniform_flow(),
                    true,
                ));
                body.extend([
                    i.clone(),
                    store,
                    // Carry the total of this spine block into the next one. The last valid
                    // entry of the scanned subgroup reductions is at spineSize - 1
                    // (wg_reduce[ local_spine_size - 1u ] in rts.wgsl).
                    previous_reduction.add_assign(subgroup_broadcast(
                        subgroup_reduction_array.element(spine_size.sub(uint(1))),
                        uint(0),
                    )),
                    workgroup_barrier(),
                ]);
                body
            },
        );

        // One workgroup scans everything. Three dispatches `numWorkgroups`
        // invocations, so past 64 of them a second workgroup scans the same
        // sums over the first's.
        kernel(
            vec![
                spine_partition_size.clone(),
                spine_aligned_size.clone(),
                spine_aligned_size.div_assign(spine_partition_size.clone()),
                spine_aligned_size.mul_assign(spine_partition_size),
                t_scan,
                previous_reduction,
                s_offset,
                self.nodes.subgroup_aligned_size.clone(),
                blocks,
            ],
            self.num_workgroups.min(self.workgroup_size),
            self.workgroup_size,
            "Spine Scan Long",
        )
    }

    /// `_getDownsweepFn()`
    fn downsweep(&self) -> Rc<ComputeFlow> {
        let UtilityNodes {
            subgroup_reduction_array,
            workgroup_offset,
            subgroup_offset,
            ..
        } = &self.nodes;
        let output_index_offset = u32::from(!self.is_inclusive);
        let output = self.unvectorized_output_buffer;

        let start_thread_base = to_const(
            None,
            subgroup_offset
                .add(invocation_subgroup_index())
                .add(workgroup_offset.clone()),
        );
        let start_thread = to_var(None, start_thread_base.clone());
        // A node each: one node read four times would be a variable itself.
        let zeros = (0..self.work_per_invocation).map(|_| self.vector(0));
        let t_scan = array(zeros.collect());

        let get_vector_data = |current: &NodeRef| {
            let element = t_scan.element_node(current.clone());
            vec![
                element.assign(self.data_buffer.element(start_thread.clone())),
                element.y().add_assign(element.x()),
                element.z().add_assign(element.y()),
                element.w().add_assign(element.z()),
                start_thread.add_assign(subgroup_size()),
            ]
        };
        let in_bounds =
            |body: Vec<NodeRef>| vec![if_then(start_thread.less_than(uint(self.vec_count)), body)];

        let load = self.work_per_invocation_block(get_vector_data, |current| {
            in_bounds(get_vector_data(current))
        });

        let prev = to_var(None, self.scalar(0));
        let lane_mask = subgroup_size().sub(uint(1)).to_var("laneMask");
        let clockwise_shift = invocation_subgroup_index()
            .add(lane_mask.clone())
            .bit_and(lane_mask.clone())
            .to_var("clockwiseShift");

        let scan = self.work_per_invocation_loop(|current| {
            let element = t_scan.element_node(current.clone());
            // previous greatest accumulated value
            let prev_acc_greatest_value =
                subgroup_shuffle(subgroup_inclusive_add(element.w()), clockwise_shift.clone())
                    .to_var("prevAccGreatestValue");
            let add_ele = prev.to(self.vec_type).add(
                invocation_subgroup_index()
                    .not_equal(uint(0))
                    .select(prev_acc_greatest_value.to(self.vec_type), self.vector(0))
                    .uniform_flow(),
            );
            vec![
                prev_acc_greatest_value.clone(),
                element.add_assign(add_ele),
                prev.add_assign(subgroup_broadcast(prev_acc_greatest_value, uint(0))),
            ]
        });

        let spine_scan_workgroup_reduction = workgroup_id()
            .x()
            .not_equal(uint(0))
            .select(
                self.reduction_buffer
                    .element(workgroup_id().x().sub(uint(1))),
                self.scalar(0),
            )
            .uniform_flow();
        let downsweep_subgroup_reduction = subgroup_index()
            .not_equal(uint(0))
            .select(
                subgroup_reduction_array.element(subgroup_index().sub(uint(1))),
                self.scalar(0),
            )
            .uniform_flow();

        let write_sweep_value = |current: &NodeRef, is_last: bool| {
            let index = to_var(
                None,
                start_thread.mul(uint(4)).add(uint(output_index_offset)),
            );
            let value = to_var(
                None,
                t_scan
                    .element_node(current.clone())
                    .add(prev.to(self.vec_type)),
            );
            let last = output.element(index.add(uint(3))).assign(value.w());
            let mut body = vec![
                output.element(index.clone()).assign(value.x()),
                output.element(index.add(uint(1))).assign(value.y()),
                output.element(index.add(uint(2))).assign(value.z()),
            ];
            if self.is_inclusive && !is_last {
                // Three's WGSL has the two variables in this order here only.
                body.insert(0, value);
            }
            if self.is_inclusive {
                // No need to worry about overwrites for inclusive
                body.push(last);
            } else {
                // The last `w` is the total, one past the end. Three compares
                // the `x`'s index with `count - 1`, which lets it through: a
                // device that clamps an index would then put the total in the
                // last element.
                body.push(if_then(index.less_than(uint(self.count - 3)), vec![last]));
            }
            body.push(start_thread.add_assign(subgroup_size()));
            body
        };
        let store = self.work_per_invocation_block(
            |current| write_sweep_value(current, false),
            |current| in_bounds(write_sweep_value(current, true)),
        );

        let mut body = vec![
            start_thread_base.clone(),
            start_thread.clone(),
            t_scan.clone(),
        ];
        body.extend(load);
        body.extend([
            prev.clone(),
            clockwise_shift.clone(),
            scan,
            if_then(
                invocation_subgroup_index().equal(uint(0)),
                vec![subgroup_reduction_array
                    .element(subgroup_index())
                    .assign(prev.clone())],
            ),
        ]);
        body.extend(self.subgroup_scan_reduction_block(|_, offset0| offset0.clone(), false));
        body.extend([
            prev.assign(spine_scan_workgroup_reduction.add(downsweep_subgroup_reduction)),
            start_thread.assign(start_thread_base),
        ]);
        body.extend(store);

        // Invocation 0 zeros what the offset left out.
        if output_index_offset > 0 {
            body.extend([
                workgroup_barrier(),
                if_then(
                    workgroup_id()
                        .x()
                        .equal(uint(0))
                        .and(invocation_local_index().equal(uint(0))),
                    vec![loop_options(
                        "x",
                        Type::U32,
                        uint(0),
                        uint(output_index_offset),
                        "<",
                        |x| vec![output.element(x.clone()).assign(self.scalar(0))],
                    )],
                ),
            ]);
        }

        kernel(
            body,
            self.num_workgroups * self.workgroup_size,
            self.workgroup_size,
            "Downsweep",
        )
    }
}
