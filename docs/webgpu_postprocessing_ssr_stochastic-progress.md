# `webgpu_postprocessing_ssr_stochastic`

Status: **graded, 0 of 100000 pixels.** Three.js r188 also scores 0 against
its own `examples/screenshots/webgpu_postprocessing_ssr_stochastic.jpg` here,
though it lists the page in `test/e2e/puppeteer.js`' exceptions. Measured on
an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 1826 draw calls and
177232 triangles; the first is 1834 and 177317.

The page is one of the three that replaced `webgpu_postprocessing_ssr` and
`webgpu_postprocessing_ssr_denoise` at r188: `dungeon_warkarma.glb` under a
shadowed sun and a quarry HDR, with stochastic SSR, `temporalReproject()` and
`recurrentDenoise()` feeding each other, and the materials shading the result
through `builtinIndirectSpecularContext()`.

## Against three's own frames

| comparison | first frame | second | twelfth |
| --- | --- | --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 | | 1447 of 100000 |
| this port vs the same JPEG | 0 of 100000 | | |
| **this port vs three's frame here**, three's comparator | | **0 of 100000** | **0 of 100000** |
| the same at 800×500, > 2 of 255 | | 3 of 400000 (max 16) | 2 of 400000 (max 10) |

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

## What is gated

| what | where |
| --- | --- |
| the first frame against three's screenshot | `tests/e2e/main.rs` |
| `SSRNode.SSR` against the page's `m17` | `tests/nodes_display_wgsl.rs` |
| the second frame's mean colour against three's, the reflection's arrival, the sky surviving the pre-pass rendered inside the beauty pass, and SSR switched off | `tests/ssr_pages_frames.rs` |
| no build or upload from the fourth frame on | the steady-frame strip of `tests/e2e/main.rs` |

A steady frame took 363 to 551 ms in a debug build with other builds going,
under the 600 ms ceiling but not by much. One run on the loaded machine
failed; its output was not kept, so that it was the ceiling is a guess.

## Divergences

- **The model and the HDR load synchronously**, where the page's callbacks
  would run.
- **The shadow map is drawn every frame.** The page sets
  `shadow.autoUpdate = false`, which the port has no counterpart for. The
  scene is still, so the map is the same.
- **TRAA is attached before the reprojection.** `attach()` installs the
  jitter where three's `setup()` claims the pipeline's view offset, and the
  page's output node reaches TRAA's setup first.
- **The order the attachments are asked for is the page's**, and matters.
  `PassNode.getTexture()` clones the output attachment as it is at the first
  request, so `velocity`, asked for before the normals are made
  nearest-filtered, stays linear, and `metalrough`, asked for after, is
  nearest.
- **`plainPass` is not built.** Only the comparison view renders it.
- **The GUI is not ported.** Its defaults are applied through the page's own
  `applyParams()`, `applyPost()` and `updateOutputNode()`; the debug outputs
  and the comparison slider are not.
