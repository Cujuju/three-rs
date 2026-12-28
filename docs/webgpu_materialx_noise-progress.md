# `webgpu_materialx_noise`

Status: **ported, not graded.** Three.js r188 scores 154 of 100000 pixels
(0.154%) against its own `examples/screenshots/webgpu_materialx_noise.jpg`
here, over the 0.1% limit. The port scores the same 154. The e2e test is
`#[ignore]`d with that reason. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu
on Vulkan.

Twenty-one spheres in the Pisa environment, each coloured by one of MaterialX's
noises over the uv or over the normal, and the last by a checkerboard on
hexagonal tiles that are turned, scaled and shifted at random.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 154 of 100000 |
| this port vs the same JPEG | 154 of 100000 |
| **this port vs three's frame here, at 800×500** | **0 of 400000 differ, max channel difference 0** |

The largest misses are on the spheres and their labels, most of them on the
hexagonal tiles, where the checkerboard is finer than a pixel.

## What the page needed

- `mx_hextile_coord()` and `mx_hextile_compute_blend_weights()`
  (`examples/jsm/loaders/materialx/MaterialXHextile.js`). The noises were
  there.

The page does not use the `ddx` and `ddy` that `mx_hextile_coord()` returns, so
they have not been compared with three.

## What is gated

| what | where |
| --- | --- |
| the hexagonal tiling's statements, and every sphere's colour statement, against three's dumps | `tests/nodes_materialx_noise_wgsl.rs` |
| the functions the noises call | `tests/nodes_mx_library.rs` |
| no build or upload in a steady frame | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- `scene.environment` is set through `PmremEnvironment`, as on the other pages
  with a cube environment.
