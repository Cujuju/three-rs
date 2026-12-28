# `webgpu_compute_sort_bitonic`

Status: **the WebGPU part is ported; the page's HTML panel is not drawn. Not
graded.** Three.js r188 scores 23288 of 100000 pixels (23.3%) against its own
`examples/screenshots/webgpu_compute_sort_bitonic.jpg` here, over the 0.1%
limit, so the e2e test is `#[ignore]`d. The page is in
`test/e2e/puppeteer.js`' exceptions. Measured on an Intel Iris Xe, Mesa 25.3.6,
wgpu on Vulkan.

Two sides each sort their own 16384 shuffled numbers, a step every 100 ms, and
start over a second after the last. The left is `BitonicSort` from
`examples/jsm/gpgpu/BitonicSort.js`, which sorts spans of a workgroup in
workgroup memory and is done in 36 steps. The right is the page's own sort,
which swaps in storage buffers only and takes 105. The colours say which halves
the next swap compares.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188, at step 27, vs its reference JPEG | 23288 of 100000 |
| this port at step 27 vs the same JPEG | 23288 of 100000 |
| **this port at step 27 vs three's frame here**, raw, at 800×500 | **0 of 400000** |
| this port at step 26 vs the reference JPEG | 32 of 100000 |

**Why three misses its reference.** The page steps on `setTimeout()`, which the
harness does not pin, so the frame it takes is at whatever step the machine got
to. The step in the JPEG was found by drawing the first 36 and taking the nearest
for each side; it is 26 for both. Three's frame
at step 26 was not taken; that it would pass follows from the third row.

The e2e test drives the pinned clock to step 26, so with `--ignored` it passes.

## What is gated

| what | where |
| --- | --- |
| every kernel of `BitonicSort`, the page's own kernels and both planes, against r188's dump | `tests/nodes_bitonic_sort_wgsl.rs` |
| the step information after each step of a short sort, whole sorts of several lengths and workgroup sizes, `u32`, `i32` and `f32` elements, a sort restarted half way, both of the page's sides | `tests/bitonic_sort_frames.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

The dump comes from `tools/dump-pages/compute_sort_bitonic.html`, which is the
page's own code run through a whole cycle, and a 512-element sort for the copy
back that 16384 elements never need.

## One difference

`BitonicSort::compute()` after some `compute_step()`s puts the buffers and the
step information back first. Three resets only its counters there, and the data
comes out unsorted.

## Not here

- The per-side readout of the step and the swap spans, and the title. They are
  HTML, not three.js output.
- The GUI. `App::highlight` is its one control.

The page gives each side a renderer and a canvas of its own. The port has one
renderer, and copies each side from a half-width target.
