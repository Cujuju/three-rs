# `webgpu_camera_logarithmicdepthbuffer`

Status: **ported, not graded.** Three.js r188 scores 1085 of 100000 pixels
(1.085%) against its own
`examples/screenshots/webgpu_camera_logarithmicdepthbuffer.jpg` here, over the
0.1% limit. The port scores 1919. The e2e test is `#[ignore]`d with that
reason. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A row of words from a micrometre to a thousand light years, seen through one
camera. Left of the bar the depth buffer is the usual one, right of it
logarithmic.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 1085 of 100000 |
| this port vs the same JPEG | 1919 of 100000 |
| both, vs the JPEG, outside the two captions | 1085 of 100000 |
| this port vs three's frame here | 834 of 100000, all in the two captions |
| **this port vs three's frame here at 800×500, outside the captions** | **2 of 400000 differ by more than 1/255: the bar's two corners** |

**Why three misses its reference.** The usual depth buffer cannot order these
surfaces, which is what the page shows, so left of the bar the winner depends
on the last bits of the depth. 1081 of the 1085 pixels are there; the
logarithmic half has the other 4.

## What the page needed

`RendererParameters::logarithmic_depth_buffer`, three's
`logarithmicDepthBuffer`:

- `NodeMaterial.setupDepth()` writes `viewZToLogarithmicDepth()` as the
  fragment's depth, or the orthographic depth under an orthographic camera.
- `depth`, `linearDepth()` and `viewportLinearDepth` convert accordingly.
- `ShadowNode.setupShadowCoord()` and `getPointShadowDepthFn()` compare the
  same kind of depth as the shadow map holds. A shadow pass now has its own
  camera's `cameraNear` and `cameraFar`; it had the defaults.

## What is gated

| what | where |
| --- | --- |
| the logarithmic half's shaders against three's dumps | `tests/nodes_logarithmic_depth_wgsl.rs` |
| the order of surfaces the usual depth buffer cannot tell apart; shadows of a directional, a spot and a point light | `tests/renderer_depth_buffers.rs` |
| the bar, the pointer and the wheel; no build or upload from the second frame on | `tests/renderer_camera_logarithmicdepthbuffer.rs` |

## Divergences

- **One canvas for two.** The page has a renderer per half, each with its own
  canvas. Here each renderer draws into a render target, on one device, and a
  quad lays them and the bar out. The approach is from Kam's port of the page
  in PR 367.
- **The captions are not drawn.** They are HTML.
- **The two ends of the bar** are square; the browser mitres the CSS border.
- **The post-processing nodes** that read the depth buffer themselves (GTAO,
  SSAO, SSGI, SSR, SSS, TRAA, TAAU, god rays and the ones built on them) still
  assume the usual depth buffer.
