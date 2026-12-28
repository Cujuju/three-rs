# `webgpu_particles_soft`

Status: **graded, passes.** 0 of 100000 pixels differ from three.js r188's own
`examples/screenshots/webgpu_particles_soft.jpg`, and all 400000 pixels of the
800x500 frame equal three's own frame for the page on Intel Iris Xe
(Mesa 25.3.6, wgpu on Vulkan).

Fifty smoke sprites fade out where they meet the statue and the ground. The
page's canvas is antialiased, so the depth they fade against is a copy of a
multisampled depth buffer.

## What was added

| area | what |
| --- | --- |
| `src/loaders/` | `PlyLoader`, `PLYLoader.js`: ascii and both binary byte orders, custom properties, faces with colours. Checked against `PLYLoader.js` itself on the files in `tests/ply/` |
| `src/nodes/tsl/` | `soft_particles()`, `addons/tsl/utils/SoftParticles.js` |
| `src/renderer/` | `copyFramebufferToTexture()` of depth under MSAA: the copy has the pass's sample count and the node builder declares it `texture_depth_multisampled_2d` (`docs/nodes.md` §61) |
| `src/materials/`, `src/nodes/builder.rs` | `positionView` read inside a sprite's opacity is the billboarded one that sprite's own setup makes |
| `examples/` | `webgpu_particles_soft.rs` |
| `tests/` | the smoke's WGSL, both stages, against the dump (`soft_particles_match_three`), `renderer_viewport_depth`, `loaders_ply`, the rung and the steady-frame entry |

## What differs

The page adds the statue when the PLY file has arrived. The port loads
synchronously and adds it last in `init()`, so that the object ids `range()`
hashes are the page's. The Inspector's three sliders are not ported: opacity,
distance and contrast stay at the values the page starts with.
