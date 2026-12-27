# `webgpu_compute_reduce`

Status: **the WebGPU part is ported; the page's HTML panel is not drawn. Not
graded.** Three.js r188 scores 2875 of 100000 pixels (2.9%) against its own
`examples/screenshots/webgpu_compute_reduce.jpg` here, over the 0.1% limit, so
the e2e test is `#[ignore]`d. The port scores 34981 (35.0%), nearly all of it
the missing panel. The page is not in `test/e2e/puppeteer.js`' exceptions.
Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

Two sides each sum their own 262144 ones with one of six algorithms, on a cycle
of one-second steps: reduce, validate (green for a right sum, red for a wrong
one), reset. The left starts on Reduce 0 shown as log2 columns, the right on
Reduce 4 shown as element 0. The frame compared is the one after the first run.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 2875 of 100000 |
| this port vs the same JPEG | 34981 of 100000 |
| this port vs three's frame here, above the panel, raw, at 800×500 | 0 of 184000 |
| **this port vs three's frame here with the page's HTML hidden**, raw, at 800×500 | **0 of 400000** |

**Why three misses its reference.** All of its misses are in the panel, whose
text is laid out with the machine's own fonts. Above it both match the
reference within 5 of 255 in every channel, which is JPEG noise.

## What is gated

| what | where |
| --- | --- |
| every kernel of the six algorithms and all four display modes, against r188's dump | `tests/nodes_compute_reduce_wgsl.rs` |
| every algorithm's sum, the per-workgroup sums of Reduce 3 and 4, grey, green and red planes, and the reset | `tests/compute_reduce_frames.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

The page itself runs two of the algorithms and shows two of the modes. The dump
comes from `tools/dump-pages/compute_reduce.html`, which is the page's own code
running all of them.

`tests/compute_reduce_frames.rs` sums random data where it can, an idea and
input from #367. Reduce 2 gets the page's ones: its first dispatch writes
elements 0 to 255 while workgroup 0 may still have them to read, in three.js as
here, so its sum is not defined on every GPU.

## Not here

- The "Subgroup Reduction Explanation" panel, its hover animation, and the
  title. They are HTML and CSS, not three.js output, and a copy of their text
  would depend on a font the page does not name.
- `GPUTimer`, `ReadbackBuffer` and the per-side readout and buffer log built on
  them.
- The GUI. `Side::set_algorithm()` and `Side::set_display()` are its menus.

The page gives each side a renderer and a canvas of its own. The port has one
renderer, and copies each side from a half-width target. Without subgroups the
page's right side fails; the port runs Reduce 2 there.
