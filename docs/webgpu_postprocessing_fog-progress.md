# `webgpu_postprocessing_fog`

Status: **graded, passing.** 0 of 100000 pixels differ from three.js r188's
own `examples/screenshots/webgpu_postprocessing_fog.jpg`. Measured on an Intel
Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 5 draw calls and 200004
triangles.

Lucy on a ground plane, in cloud fog. The clouds are raymarched through a 96³
noise volume into an 8-bit red target at 0.4 of the resolution, and a 5×5
joint bilateral filter guided by the full-size, multisampled depth brings them
back to full size.

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 |
| this port vs the same JPEG | 0 of 100000 |
| **this port vs three's frame here**, 800×500, byte for byte | **0 of 400000** |

## What the page needed

- `PLYLoader.js`, as `loaders::PlyLoader`, for `Lucy100k.ply`.
- `RTTNode`'s `type` and `resolutionScale` options, as `RttOptions`'
  `texture_type` and `resolution_scale`.

## Against the dump

| three's module | gate |
| --- | --- |
| `m07` fragment, the raymarch (`RTT`) | `nodes_postprocessing_fog_wgsl`, statement for statement |
| `m09` fragment, the filter, the composite and the output (`RenderPipeline`) | the same |
| the noise volume's 884736 bytes | `postprocessing_fog_volume_matches_three`, a hash of what the page's function returns |

The port's raymarch quad writes a `vec4` where three's writes an `f32`, and
the red target keeps the first channel of it.

## What is left out

- The inspector's GUI. Its settings are public fields and setters on the
  example's `App` and `Fog`, and an e2e test covers the three filters, the
  density, the grid and the resolution scale.
- The page has no web-gallery entry yet; it runs in the native viewer as
  `postprocessing_fog`.
