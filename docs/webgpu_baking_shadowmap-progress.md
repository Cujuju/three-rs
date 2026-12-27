# `webgpu_baking_shadowmap`

Status: **ported, not graded.** Three.js r188 scores 46249 of 100000 pixels
(46.2%) against its own `examples/screenshots/webgpu_baking_shadowmap.jpg`
here, over the 0.1% limit, and lists the page in `test/e2e/puppeteer.js`'
exceptions under "Need more time to render". The port scores the same 46249.
The e2e test is `#[ignore]`d with that reason, as
`webgpu_postprocessing_ssr_mirror`'s is. Measured on an Intel Iris Xe, wgpu on
Vulkan against Chrome 153.

The page was `webgpu_shadowmap_progressive` before r188 (#36062). A model on a
floor is lit by `ProgressiveLightMapGPU` alone: four shadow-casting lights jump
around every frame, and the add-on averages what they do into a light map.

## Against three's own frames

| comparison | frame 1 | frame 3 | frame 12 | frame 300 |
| --- | --- | --- | --- | --- |
| three.js r188 vs its reference JPEG, of 100000 | 46249 | | | 43800 |
| this port vs the same JPEG, of 100000 | 46249 | | 46187 | 43800 |
| **this port vs three's frame here**, pixels > 2 of 255, of 400000 | **0** | **0** | **0** | **0** |
| the same, any difference at all | 0 | 1 (by 1) | 0 | 2 (by 1) |

**Why more than one frame.** The e2e harness, three's and this one, takes the
page's first frame. The light map then holds one sample at a weight of 1/200,
so the picture is nearly black and says little about the accumulation. The
later columns are the ones that show the feature.

Three's later frames are `tools/dump-webgpu.mjs --html` on copies of the page
whose `requestAnimationFrame` runs that many callbacks before it sets
`_renderFinished`, where `deterministic-injection.js` runs one. In the copies
`animate()` draws from a second generator with the harness's own formula and
seed. Three's `generateUUID()` also calls `Math.random()`, so the page's own
sequence depends on how many objects three happens to have made by then, and no
port can follow it. The first frame draws no random number before it renders.

**Why three misses its reference.** Not only for want of time. The port's
picture has settled by frame 3000 and still scores 41833: the reference's floor
is about 2.4 times brighter in linear light. Why was not established.

## What is gated

| what | where |
| --- | --- |
| the uv-space phong material and the blur plane, both stages, against the page's `m00`, `m01`, `m04`, `m05` | `tests/nodes_display_wgsl.rs` |
| the light-mapped phong material in fog against `m07` | `tests/nodes_display_wgsl.rs` |
| the map filling and settling, the map swap, hard shadows going soft, the blur plane | `tests/baking_shadowmap_frames.rs` |
| `uv1`, the lights' move to the internal scene, objects without uvs | `src/addons/misc/progressive_light_map_gpu.rs` |
| `potpack` against the module three vendors, run under node | `src/addons/libs/potpack.rs` |
| the model's edges loading as `LineSegments` | `tests/gltf_loader.rs` |
| no build or upload from the third frame on (the second is the first to draw the other map) | `tests/baking_shadowmap_frames.rs`; also listed in the steady-frame strip of `tests/e2e/main.rs`, which today stops at an earlier page |

## Divergences

- **The model loads synchronously**, at the end of `init()`, where the page's
  loader callback would run.
- **The gizmos are drawn but not wired to the pointer.** The GUI is not ported;
  its defaults are `App::params`.
- **Two materials where three has one.** A node in the port cannot be pointed
  at another texture, so `ProgressiveLightMap` has one uv-space and one blur
  material per map it reads. Its doc comment lists this and the rest.
