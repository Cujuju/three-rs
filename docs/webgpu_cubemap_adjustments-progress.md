# `webgpu_cubemap_adjustments`

Status: **green.** 33 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, limit 100 (0.1%). Three itself scores the same 33 against
its reference here. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.
A steady frame is 5 draw calls and 25373 triangles, 6.6 ms in a debug build.

DamagedHelmet between two metal spheres, lit by one graph that is also the
background: two equirectangular HDRs, each read through its own rotation
matrix, blended by height, then mixed with `normalWorld`, scaled, hue-shifted
and saturated.

The first version of this port is Kam's, from #367. Two things changed: the
page's `setGroup( renderGroup )` uniforms are render-group members here too,
and the background's graph is built inside the skybox's `BackSide` material.

## Against three's own frame

At 800×500, 110 of 400000 pixels differ by more than 2 of 255 (max 16). They
are all on the helmet.

## What is gated

| what | where |
| --- | --- |
| the background's graph and render uniforms against `m08`, the spheres' environment graph and render uniforms against `m10` | `tests/nodes_cubemap_wgsl.rs` |
| the frame | `webgpu_cubemap_adjustments` in `tests/e2e/main.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

The page's defaults leave the rotations at identity, the hue at 0, the
saturation at 1 and `procedural` at 0, so the graded frame does not show any of
them. The WGSL gate is what covers them, `normalWorld`'s flip on the background
included.

## Divergences

- **`getEnvironmentNode()` takes the level as an argument**, because the port
  has no node context to read `getTextureLevel` from.
- **The GUI is not ported.** `Adjustments` holds every value it moves.
