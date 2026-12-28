# `webgpu_cubemap_dynamic`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, limit 100 (0.1%). Three itself scores the same 0 against
its reference here. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.
A steady frame is 57 draw calls and 32421 triangles, 110 ms in a debug build:
six captures at 256², their mip chain, the prefilter's levels and the frame.

A metal sphere between a box and a torus knot, all circled by the camera. A
`CubeCamera` captures everything but the sphere each frame, and the sphere
reflects the PMREM of the capture.

The first version of this port is Kam's, from #367. The sphere is hidden
through `material.visible` now, as the page does it, and the renderer's part
follows r188's `needsPMREMUpdate` with no version kept by the page.

## Against three's own frame

At 800×500, no pixel differs by more than 1 of 255.

## What the page needed

- **`Texture.pmremVersion`.** `CubeCamera::update` ends with
  `needsPMREMUpdate`, and `PmremEnvironment::update` filters again when the
  version has moved, into the same render target.
- **A generator that builds nothing the second time.** `CubeMapGenerator` made
  a new mesh and a new material for each of its passes, so filtering again cost
  7 WGSL builds, 14 buffers and 14 bind groups. Each material keeps its box
  now, and those counts are 0.

## What is gated

| what | where |
| --- | --- |
| a second capture is filtered again into the same PMREM, the sky's is not, and no capture means no work | `tests/renderer_dynamic_cubemap.rs` |
| the frame | `webgpu_cubemap_dynamic` in `tests/e2e/main.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

The graded frame is the first, whose PMREM is new either way, so only the
first of these covers `needsPMREMUpdate`.

## Divergences

- **The PMREM is filtered after the capture, before the frame.** Three filters
  it inside the frame, from `PMREMNode.updateBefore()`. Nothing reads it in
  between: the sphere is hidden in the capture.
- **The GUI is not ported.** The values it moves are fields of the scene, the
  renderer and the materials.
