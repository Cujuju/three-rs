# `webgpu_lightprobes`

Status: **graded, 0 of 100000 pixels.** At 800×500, before the grader
downscales, 0 of 400000 pixels differ from three.js r188's own frame here,
with the probe spheres hidden (the page's first frame) and shown. Three scores
0 against its reference too. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu
on Vulkan.

A Cornell box under one point light. A `LightProbeGrid` of 6×6×6 probes is
baked from the scene three bounces deep before the first frame.

## What the page needed

| three.js r188 | here |
| --- | --- |
| `LightProbeGrid.bake()` (`examples/jsm/lighting/LightProbeGrid.js`) | `src/addons/lighting/light_probe_grid_bake.rs` |
| `LightProbeGridHelper` (`examples/jsm/helpers/LightProbeGridHelper.js`) | `src/addons/helpers.rs` |
| `LightShadow.autoUpdate` / `needsUpdate`, which the bake uses to render each shadow map once | `src/lights/light_shadow.rs`, `Renderer::render_shadows` |

## What is gated

| what | where |
| --- | --- |
| the projection onto spherical harmonics and the seven packing materials, whole fragment stages against the page's | `tests/nodes_light_probe_grid_bake_wgsl.rs` |
| the grid's node against a lit material's | `tests/nodes_light_probe_grid_wgsl.rs` |
| the helper's spheres against three's pixels, a bake in ranges against a whole one, bounces, the bake's errors | `tests/lightprobes_frames.rs` |
| a shadow map kept with `auto_update` off, and rendered once for `needs_update` | `tests/renderer_shadow_update.rs` |
| the frame, and no build or upload from the second frame on | `tests/e2e/main.rs` |

## Divergences

- **The DOM is not ported.** The `Light Probes` panel is the example's
  `App::params`: `enabled` and `show_probes` take effect on the next frame, and
  the others when the example's `bake()` is called.
