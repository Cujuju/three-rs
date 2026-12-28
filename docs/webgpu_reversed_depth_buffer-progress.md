# `webgpu_reversed_depth_buffer`

Status: **ported, not graded.** Three.js r188 scores 1329 of 100000 pixels
(1.329%) against its own
`examples/screenshots/webgpu_reversed_depth_buffer.jpg` here, over the 0.1%
limit. The port scores 2590. The e2e test is `#[ignore]`d with that reason.
Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

Five pairs of squares, a red one just in front of a green one, up to 3200 units
away. They are drawn with the usual, a logarithmic and a reversed depth buffer,
side by side.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 1329 of 100000 |
| this port vs the same JPEG | 2590 of 100000 |
| this port vs three's frame here | 1263 of 100000, all in the three captions |
| **this port vs three's frame here, outside the captions** | **0 of 100000** |

**Why three misses its reference.** The squares of a pair are 0.0002 of their
size apart. Where a depth buffer cannot tell them apart, the winner depends on
the last bits of the depth, which are the GPU's own. That is most of the usual
panel, and the farthest pair of the other two.

## What the page needed

`RendererParameters::reversed_depth_buffer`, three's `reversedDepthBuffer`:

- `Renderer._updateCamera()` gives the camera a projection with the near plane
  at a depth of 1 and the far plane at 0. The frustum follows.
- The depth buffer is `depth32float`, cleared to 0, and each material's
  `depthFunc` is turned round.
- `viewZToPerspectiveDepth()`, `perspectiveDepthToViewZ()` and the nodes built
  on them read the renderer's kind of depth when the shader is built.
- A shadow camera is reversed with the renderer, for every light, `CSMShadowNode`
  and `TileShadowNode`. The map's comparison and the bias change sign with it.
- `SkyMesh`, GTAO, SSGI, TRAA, TAAU, the VXGI volume, `CameraHelper`,
  `CubeCamera` and the sorting of a `BatchedMesh` have the branch three's do.

The page also draws a logarithmic pipeline. `NodeMaterial.setup()` writes a
depth only into a target that has a depth buffer; the port wrote it
into one that has none too, and wgpu refuses that pipeline.

With both parameters on, the reversed one wins, with three's warning.

## What is gated

| what | where |
| --- | --- |
| the page's quads against three's dumps; the conversions, a spot, a point and a VSM shadow against `tools/dump-pages/reversed_depth.html` | `tests/nodes_reversed_depth_wgsl.rs` |
| the order of surfaces; a sky, a background and a `pass()`'s depth; shadows of each kind of light, PCF and VSM, tiles and cascades | `tests/renderer_depth_buffers.rs` |
| what the page is there to show; no build from the second frame on | `tests/renderer_reversed_depth_buffer.rs` |
| the raycaster and the frustum under a reversed projection | `tests/core_raycaster.rs`, `tests/math_frustum.rs` |

## Divergences

- **One canvas for three.** The page has a renderer per panel, each with its
  own canvas. Here each renderer draws into a render target, on one device, and
  a quad lays them out.
- **The captions are not drawn.** They are HTML.
- **Not ported:** the reversed branches of three's meshlet and visibility
  pipelines and of `Sculptor`, which the port does not have.
