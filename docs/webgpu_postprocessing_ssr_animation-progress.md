# `webgpu_postprocessing_ssr_animation`

Status: **graded, 2 of 100000 pixels.** Three.js r188 also scores 2 against
its own `examples/screenshots/webgpu_postprocessing_ssr_animation.jpg` here,
though it lists the page in `test/e2e/puppeteer.js`' exceptions. Measured on
an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 37 draw calls and
30225 triangles; the first is 39 and 30238.

The page is one of the three that replaced `webgpu_postprocessing_ssr` at
r188: three striped metal spheres and an emissive torus knot moving over a
polished floor, through the denoised chain of
`webgpu_postprocessing_ssr_stochastic` with `traa()` alone behind it.

## Against three's own frames

| comparison | first frame | second | twelfth |
| --- | --- | --- | --- |
| three.js r188 vs its reference JPEG | 2 of 100000 | | 40392 of 100000 |
| this port vs the same JPEG | 2 of 100000 | | |
| **this port vs three's frame here**, three's comparator | | **0 of 100000** | **0 of 100000** |
| the same at 800×500, > 2 of 255 | | 0 of 400000 (max 1) | 0 of 400000 (max 1) |

**Why later frames.** SSR traces the *previous* frame's beauty pass, and the
e2e harness, three's and this one, takes the page's first frame. Three draws
that one before `TemporalReprojectNode.setup()` has run, because only the
denoiser samples the reprojection and it updates its input before it draws.
So the denoised reflection is black with full coverage, and the materials,
which take it in place of the environment, get no environment specular at
all. The later frames are the ones that show the feature.

Three's frames are `tools/dump-webgpu.mjs --html` on copies of the page whose
`requestAnimationFrame` runs two and twelve callbacks before it sets
`_renderFinished`, where `deterministic-injection.js` runs one.

The harness pins the clock, so in every frame compared the objects stand
still at `time = 0`. **Reprojection under motion has not been compared with
three's.**

## What is gated

| what | where |
| --- | --- |
| the first frame against three's screenshot | `tests/e2e/main.rs` |
| the second and twelfth frames' mean colour against three's, and the reflection arriving and settling | `tests/ssr_pages_frames.rs` |
| no build or upload from the fourth frame on | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **TRAA is attached before the reprojection.** `attach()` installs the
  jitter where three's `setup()` claims the pipeline's view offset, and the
  page's output node reaches TRAA's setup first.
- **`spatialAA` is not built.** The page shows its `smaa()` with TRAA off.
- **The GUI is not ported.** Its defaults are applied through the page's own
  `updateParameters()` and `updateOutput()`; the other outputs are not.
