# `webgpu_tsl_noise_smoothing`

Status: **ported, not graded.** Three.js r188 scores 30358 of 100000 pixels
(30.358%) against its own `examples/screenshots/webgpu_tsl_noise_smoothing.jpg`
here, over the 0.1% limit. The port scores 29974. The e2e test is `#[ignore]`d
with that reason. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A shaded sphere is dithered to black and white with one noise sample per pixel:
white noise on the left, Hierarchical Hashed Weyl noise on the right. The
average over the frames and a blur over the neighbours bring the greys back.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 30358 of 100000 |
| this port, first frame, vs the same JPEG | 29974 of 100000 |
| this port, 60th frame, vs the same JPEG | 1851 of 100000 |
| this port, 300th frame, vs the same JPEG | 1798 of 100000 |
| this port vs three's frame here, at 800×500 | 5173 of 400000 differ, all in the captions |
| **the same, above the captions (800×450)** | **0 differ, max channel difference 0** |

The last row also holds for a copy of the page that starts on the uniform mode
and the interleaved gradient noise, at a pixel size of 3, without the blur.

**Why three misses its reference.** The JPEG shows the average of many frames,
and the harness draws the first, which is black and white dots under a 7×7
blur. Three lists the page among the exceptions of its `puppeteer.js`, under
"Timming issues?". The frames above were tried to check that; they are not a
score. Most of what is left at 300 frames is along the line between the halves
and at the outline of the sphere.

## What the page needed

- `hierarchical_hashed_weyl()`, with `hierarchical_hashed_weyl_step()` for the
  addon's fourth argument, and `bind_hierarchical_hashed_weyl()`
  (`examples/jsm/tsl/utils/HierarchicalHashedWeyl.js`).
- `GaussianBlurNode` gives its targets the type of the texture it blurs. A
  32-bit float texture fell back to 8 bits.

`bind_hierarchical_hashed_weyl()` is not used by the page and has not been
compared with three.

## What is gated

| what | where |
| --- | --- |
| the fragments of the generating quad, both blur passes and the display quad, against three's dumps | `tests/nodes_tsl_noise_wgsl.rs` |
| what the average converges to with each noise, what starts it again, and the sizes of the targets | `tests/renderer_tsl_noise_smoothing.rs` |
| no build or upload from the third frame on | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **Two of each quad.** The page swaps the textures behind `history` and
  `current` after each frame. A texture is part of a graph's identity here, so
  there is a generating quad, a blur and a display quad per target.
- **The first history is allocated by hand**, with `init_render_target()`.
  Three allocates a target when it is first sampled.
- **The captions and the frame counter are not drawn.** They are HTML.
- **The panel is functions**, `set_mode()` and the rest.
