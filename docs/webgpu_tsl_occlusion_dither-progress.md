# `webgpu_tsl_occlusion_dither`

Status: **graded, 0 of 100000 pixels** against three.js r188's
`examples/screenshots/webgpu_tsl_occlusion_dither.jpg`. Three.js itself scores
0 here. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A character walks behind walls and pillars, and every fragment inside the cone
from the camera to the character is dithered away.

At 800×500 the port's frame is three's own frame here byte for byte.

## What it needed

`maskShadowNode` (`MeshBasicNodeMaterial::mask_shadow_node`), new in the port:
`Renderer._getShadowNodes()` puts `maskShadowNode || maskNode` in the shadow
material, so `bool( true )` keeps the shadow of what the mask cuts away.
`tests/nodes_tsl_occlusion_dither_wgsl.rs` compares the walls' mask and their
shadow fragment with three's dumps.

## The graded frame has no dither

`bayer16()`'s matrix is a PNG that three only starts to decode while the first
frame renders. Until it arrives it reads zero, and a zero threshold cuts
everything the cone touches. The harness grades that frame. The dither shows
from the second frame on, in three and in the port.

## Not ported

The inspector's panel. Its values are `App::uniforms` and `App::paused`.
