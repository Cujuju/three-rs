# `webgpu_compute_texture_3d`

Status: **graded, passing.** 0 of 100000 pixels differ from
`examples/screenshots/webgpu_compute_texture_3d.jpg`, as for three.js r188
itself. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A kernel fills a 200³ `Storage3DTexture` with MaterialX noise that drifts with
`time`, every frame, and a box in front of a canvas-gradient sky raymarches it
as cloud. Against three's own frame at 800×500, no channel is more than 1 of
255 away.

## What the page needed

* **`Renderer::update_frame()`**, three's `Renderer.updateFrame()`. The page
  dispatches before it renders, and the port otherwise starts a frame at the
  first render, so the kernel read the last frame's `time` (`docs/nodes.md`
  §57.3).
* **The coordinate of `textureStore()`** is now built as three builds it: the
  coordinate node converted to `uvec2` or `uvec3`. A `vec3( x, y, z )` of
  integers goes through `vec3<f32>`, as in three's module. Before, the port
  took any joined coordinate apart.

## What is gated

| what | where |
| --- | --- |
| the picture | `webgpu_compute_texture_3d` in `tests/e2e/main.rs` |
| the kernel's and the cloud's WGSL, against r188's dump | `tests/nodes_texture_wgsl.rs` |
| the second row of the 125000-workgroup dispatch, by readback; the kernel and the render both following this frame's `time`; `update_frame()`'s own step | `tests/compute_texture_3d_frames.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

The kernel's noise functions are emitted in another order than three's, so the
gate matches each by its text.

The readback test follows the one contributed in #367.
