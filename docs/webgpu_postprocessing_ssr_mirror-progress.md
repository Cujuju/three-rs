# `webgpu_postprocessing_ssr_mirror`

Status: **ported, not graded.** Three.js r188 scores 5388 of 100000 pixels
(5.4%) against its own
`examples/screenshots/webgpu_postprocessing_ssr_mirror.jpg` here, over the
0.1% limit, and lists the page in `test/e2e/puppeteer.js`' exceptions. The
port scores 5368. The e2e test is `#[ignore]`d with that reason, as
`webgpu_postprocessing_retro`'s is. Measured on an Intel Iris Xe, Mesa 25.3.6,
wgpu on Vulkan. A frame is 24 draw calls and 45750 triangles.

The page is one of the three that replaced `webgpu_postprocessing_ssr` at
r188: `steampunk_camera.glb` on a rough mirror disc, with SSR's mirror path,
its blur chain and SMAA.

## Against three's own frames

| comparison | first frame | after 12 frames |
| --- | --- | --- |
| three.js r188 vs its reference JPEG | 5388 of 100000 | 10060 of 100000 |
| this port vs the same JPEG | 5368 of 100000 | 10047 of 100000 |
| **this port vs three's frame here**, three's comparator | **0 of 100000** | **2 of 100000** |
| the same at 800×500, > 2 of 255 | 391 of 400000 (max 86) | 1541 of 400000 (max 108) |

The pixels left at 800×500 are scattered over the model. None are on the
disc, where the two frames are within 2 of 255.

**Why two frames.** SSR traces the *previous* frame's beauty pass. The e2e
harness, three's and this one, takes the page's first frame, when that pass
has never been drawn, so the graded frame has no reflection in it. The next
frames add a bounce each, and a still scene settles by the eighth. The
"after 12 frames" column is the one that shows the feature.

Three's twelfth frame is `tools/dump-webgpu.mjs --html` on a copy of the page
whose `requestAnimationFrame` runs twelve callbacks before it sets
`_renderFinished`, where `deterministic-injection.js` runs one.

**Why three misses its reference.** The JPEG was last taken in #35432, which
renamed the examples. The reflection moved into the materials after that
(#35767, #35966), and the picture changed: the reference has SSR added on top
of the environment, r188 has it in the environment's place. Neither frame of
either renderer reaches it.

## What is gated

| what | where |
| --- | --- |
| `SSRNode.SSR`, `.Copy` and `.Blur` against the page's `m20`–`m22` | `tests/nodes_display_wgsl.rs` |
| the reflection: absent on frame one, present on frame two, settles, red under the red casing, gone when the context is | `tests/ssr_mirror_frames.rs` |
| no build or upload from the third frame on (the second meets each half of the swapped pre-pass depth over its other allocation) | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **The model loads synchronously**, after the floor is added, where the
  page's loader callback would run.
- **The order the attachments are asked for is the page's**, and matters.
  `PassNode.getTexture()` clones the output attachment as it is at the first
  request, so `metalrough`, asked for before the normals are made
  nearest-filtered, stays linear, and `velocity`, asked for after, is nearest.
- **The GUI is not ported.** Its defaults are applied through the page's own
  `updateParameters()` and `updateOutput()`; the `SSR`, `SSR DN` and
  `Coverage` views and the model `roughness` slider are not.
