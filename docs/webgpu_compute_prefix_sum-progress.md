# `webgpu_compute_prefix_sum`

Status: **ported and graded, 0 of 100000 pixels from the reference.** Measured
on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan, subgroups of 8 to 32.

16384 ones become their exclusive running sum, `0, 1, 2, …`, and a second later
ones again. A plane shows them in rows of 128, white for zero. The sum is
`PrefixSum` from `examples/jsm/gpgpu/PrefixSum.js`: with subgroups a reduction
of each workgroup's 1024 elements, a scan of those sums and a downsweep;
without, one invocation.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG, after the first sum | 0 of 100000 |
| **this port vs the same JPEG** | **0 of 100000** |
| this port vs three's frame here, raw, at 800×500 | 0 of 400000 |
| the same after the reset | 0 of 400000 |

The page's timer is a `setTimeout()`, which the harness does not pin. Of four
dumps of three's page here, three had the sum and one had the ones, which is
12390 of 100000 from the reference. The page is not in
`test/e2e/puppeteer.js`' exceptions. The e2e test draws the first frame, where
the clock is zero and the sum is done.

## What is gated

| what | where |
| --- | --- |
| the addon's five kernels for `u32`, `i32` and `f32`, the page's reset and its plane, against r188's dump | `tests/nodes_prefix_sum_wgsl.rs` |
| both kinds of sum for 1 to 4194304 elements, other workgroup sizes and work per invocation, each element type, the sum without subgroups, the page's cycle | `tests/prefix_sum_frames.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

The page runs three of the kernels. The dump comes from
`tools/dump-pages/compute_prefix_sum.html`, the page's own code followed by the
rest.

## Differences from three.js

- **The last write of an exclusive sum.** Three's guard compares the index of a
  `vec4`'s `x` with `count - 1`, so the last `w`, the total, is written one past
  the end. WebGPU lets a device clamp that onto the last element. The port
  compares with `count - 3`. The WGSL gate names this one constant.
- **More than 65536 elements.** Three then dispatches the long scan as several
  workgroups, each of which scans all the sums again in place. The port
  dispatches one.
- **A length that is not a multiple of four** is summed by one invocation. Three
  reads the buffer as `vec4`s, and the last few elements are outside them.
- **`workPerInvocation` over 4.** The long scan's array has 16 elements in three
  and as many as the loop over it needs here.
- An output that is the input panics. In three it fails WebGPU's validation.

An integer reduction goes through three's `dot()`, which adds `f32`s, here as
there. Each invocation's part, 16 elements by default, is exact up to 2^24.

## Not here

The GUI: one button that logs the sums and checks them.
