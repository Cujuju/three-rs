# `webgpu_lights_rectarealight`

Status: **ported; three.js misses its own reference here, and the port matches
three.** Three.js r188 scores 127 of 100000 pixels (0.127%) against its own
`examples/screenshots/webgpu_lights_rectarealight.jpg` on this machine, over
the 0.1% limit. The port scores the same 127. The e2e test is `#[ignore]`d
with that reason, as `webgpu_postprocessing_retro`'s is. Measured on an Intel
Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 9 draw calls and 6419
triangles.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 127 of 100000 |
| this port vs the same JPEG | 127 of 100000 |
| **this port vs three's frame here**, three's comparator | **0 of 100000** |
| the same at 800x500, any difference at all | 0 of 400000 |

## What is gated

| what | where |
| --- | --- |
| the floor's and the knot's whole `main()` against the page's `m01` and `m03`, and the order of the rectangle's corners | `tests/nodes_display_wgsl.rs` |
| the clearcoat branch, which the page does not reach, against a dump of `tools/dump-pages/rect_area_clearcoat.html` | `tests/nodes_display_wgsl.rs` |
| the LTC functions | `tests/nodes_tsl_batch.rs` |
| the four LTC tables byte for byte, the light's power, `RectAreaLightHelper`'s geometry, pose and colours, against the checkout run under node | `tests/rect_area_light.rs` |
| the half axes of a turned and scaled light | `src/lights/light_object.rs` |
| no build or upload after the first frame | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **`RectAreaLightHelper.updateMatrixWorld()` is called by the page.** Three's
  traversal calls the override; the port's cannot, so `animate()` calls
  `RectAreaLightHelper::update_matrix_world()` after it turns a light, as every
  helper in `src/helpers/` is updated.
- **A `RectAreaLight` without tables is skipped with a warning.** Three throws
  while it builds the material if `RectAreaLightNode.setLTC()` was not called.
- **`setLTC()` is per thread**, where three's is per module.
- **The inspector is not ported.** It draws nothing into the frame.
