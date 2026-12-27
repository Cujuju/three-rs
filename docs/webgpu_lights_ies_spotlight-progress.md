# `webgpu_lights_ies_spotlight`

Status: **ported; the e2e rung passes at 0 of 100000 pixels.** Three.js r188
scores the same 0 against its own
`examples/screenshots/webgpu_lights_ies_spotlight.jpg` on this machine.
Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 6 draw
calls and 51 triangles.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 |
| this port vs the same JPEG | 0 of 100000 |
| **this port vs three's frame here**, three's comparator | **0 of 100000** |
| the same at 800x500, any difference at all | 872 of 400000, blue only, by at most 7 of 255 |

The 872 pixels are on the top of the box, and are the first divergence below.

## What is gated

| what | where |
| --- | --- |
| the box's and the floor's whole `main()` against the page's `m01` and `m05`, and the profile's lookup expression | `tests/nodes_display_wgsl.rs` |
| the output pass with `renderer.dithering` against the page's `m07`, and the noise's constants | `tests/nodes_display_wgsl.rs` |
| every texel of every profile in `examples/ies`, and of files written for the branches those do not reach, as half float, float and byte, against `IESLoader` run under node | `tests/loaders_ies.rs`, `tools/ies_reference.mjs` |
| malformed files are errors | `tests/loaders_ies.rs` |
| `renderer.dithering` is saved and restored around nested renders | `src/renderer/renderer_state.rs` |
| no build or upload after the first frame | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **The box reads the current frame's shadow matrix.** The profile's twist
  angle goes through `lightShadowMatrix( light )`, which for a light that casts
  shadows is only updated by its `ShadowNode`. The box does not receive
  shadows, so it has none, and three draws it before the floor, whose nodes do
  the update: on the box three uses the matrix of the frame before, and the
  identity on the first. The port updates every light's matrix before it draws.
  Evaluating the page's lighting in double precision under node gives the
  port's values with the current matrix and three's with the identity. Only
  the blue light shows it: the red and white profiles are symmetric around the
  axis, and the green light's is not visibly affected here.
- **A malformed file is an `Error::Ies`.** Three throws or never returns. The
  port also reads numbers across line ends, where three needs each block to end
  with its line.
- **`IesSpotLight::new()` returns a plain spot light object**, whose `ies_map`
  selects the profile; there is no separate light kind.
- **`renderer.dithering` needs an output pass.** With `LinearSrgb` as the
  output colour space the port runs none, for dithering as for tone mapping.
  Three runs one for either.
- **The inspector is not ported.** It draws nothing into the frame. Its
  `helper` checkbox is the example's `set_helper_visible()`.
