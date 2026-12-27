# `webgpu_lights_dynamic`

Status: **graded, passing.** 0 of 100000 pixels differ from three.js r188's own
`examples/screenshots/webgpu_lights_dynamic.jpg`, and three.js itself differs
by 0 on this machine. The 800 x 500 frame has three's own RGB in every one of
the 400000 pixels. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A
frame is 71 draw calls and 1917411 triangles with 3 distinct programs, and a
steady one builds nothing.

Point lights circle over a field of standard-material shapes, with their number
changed at run time. `renderer.lighting = new DynamicLighting( { maxPointLights:
16 } )` reads them from uniform arrays, so a light more or less compiles
nothing but its own marker.

## Reconciling with the plans

There is no scout plan. The rung follows `examples/webgpu_lights_dynamic.html`
at r188, and three's WGSL was dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_lights_dynamic/` (uncommitted).

## What was added

| area | what |
| --- | --- |
| `src/addons/lighting/` | `DynamicLighting` and its options; `LightDataNode`, the five data nodes of `tsl/lighting/data/` in one type |
| `src/renderer/` | `Renderer::lighting`; the batched lights leave the pass's light list and fill the arrays |
| `src/materials/` | every lighting model's `direct()` can run in the loop over an array, and add to a sum of its own |
| `src/materials/physical.rs` | `multiScatteringCompensation` is the constant of `start()` that it is in three, not worked out again in each loop |
| `examples/` | `webgpu_lights_dynamic.rs`, with the GUI's parameters as methods of `App` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tools/dump-pages/dynamic_lights.html` | every batched kind under every lighting model, which the page does not have |
| `tests/nodes_display_wgsl.rs` | the page's fragment stage and the ten of the dump page, against the dumps |
| `tests/renderer_dynamic_lighting.rs` | the dump page's frame against three's; lights added, removed and in excess compile nothing |
| `tests/e2e/main.rs` | the rung, its steady frame, and `lights_dynamic_settings_change_the_frame` over the GUI's controls |

## What three does that is worth knowing

- **The two modes are not the same picture.** `AmbientLightNode` and
  `HemisphereLightNode` also reflect the light (`indirectRadiance`), and the
  data nodes only add to the irradiance. With `dynamic` off a few thousand
  pixels of this page change by more than 8 levels.
- **All five kinds in one scene do not draw.** With a physical material that is
  13 uniform buffers in the fragment stage, and Chrome's limit is 12. The dump
  page has two scenes for that reason.
- **A light over the maximum is left out**, with a warning on every render. The
  port prints each text of it once.

## What is not ported

- The page's `dynamic` switch makes a new renderer. The port changes
  `Renderer::lighting` on the one it has.
- `renderer.inspector` draws nothing into the canvas.
