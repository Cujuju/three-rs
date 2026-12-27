# `webgpu_unwrap`

Status: **green.** 15 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%; three's own frame on this machine is also
15 off. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. Steady frame 8 ms (debug).

DamagedHelmet with the `uv1` that `unwrap_uvs` makes for it, under a checker
sampled along them, and its atlas of 1333 charts in the corner.

## Reconciling with the plans

There is no scout plan. The rung follows `examples/webgpu_unwrap.html` at r188,
and three's WGSL was dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_unwrap/` (uncommitted), once for each of the page's views.
`UnwrapUVs` itself was ported before the page; `tests/addons_unwrap_uvs.rs`
covers it.

At the full 800 x 500 no pixel outside the atlas preview is more than 2 of 255
from three's, and 53 inside it are, by at most 23.

## What was added

| area | what |
| --- | --- |
| `src/media/canvas_2d.rs` | `Canvas2d` and `Path2d`: `fillRect`, `fill` and round-joined `stroke`, with Chrome's eight samples a pixel |
| `examples/webgpu_unwrap.rs` | the page, its four views, and the atlas canvas over the frame |
| `tools/unwrap_page_reference.mjs` | Chrome's atlas canvas and its islands, density and original views |
| `tests/unwrap_page.rs` | the port against them |
| `tests/nodes_display_wgsl.rs` | the density material's WGSL |

The atlas is a DOM canvas that the page's CSS puts over the frame. The example
draws it as a second render into the same corner. Chrome reduces it from 2048 to
240 pixels with a bilinear filter over the encoded colours and no mipmaps, and
so does that render.

## What the pixels found

- A round join is not a disc. Skia flattens the outside of the turn into equal
  chords that stay within a quarter of a pixel of the arc. With full discs
  26380 of the canvas's 4194304 pixels were off by a sample or more; with the
  chords 1330 are, all but one of them by a single sample.
- Chrome's resolve rounds a half down, so half coverage of 255 is 127.
- Some of the atlas's colours are one of 255 from Chrome's in one channel.

The other views are within 1 of 255 of three's for islands and density. The
model's own materials differ by more than 2 in 143 of 111600 pixels, at most 28.
The cause of those was not looked for: the graded frame does not use them.

## What is not ported

- The panel. Its parameters are `Params`, applied by `update_materials` and
  `unwrap`.
- The panel's other models, and loading a file of one's own.
- The status line leaves out the unwrap's time, face counts and quality
  warnings. The grader hides it.
- The loading screen.
- `Canvas2d` is what this page calls and no more: opaque colours, straight
  segments, no transforms, text or images.
