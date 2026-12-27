# `webgpu_volume_aurora`

Status: **green.** 1 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame on this machine is also
1 off, and the port's 800x500 frame equals it byte for byte. Intel Iris Xe,
Mesa 25.3.6, wgpu on Vulkan. Steady frame 15 to 19 ms (debug).

An aurora over a mountain lake. The aurora is a `VolumeNodeMaterial` that
neither scatters nor absorbs, only glows. It has a scene of its own, drawn at
0.4 of the resolution, blurred and added to the scene pass. The lake is a
`reflector()` that shows a second copy of the aurora, on a layer only the
reflection's camera has.

## Reconciling with the plans

There is no scout plan. The page follows
`examples/webgpu_volume_aurora.html` at r188, with three's WGSL dumped by
`tools/dump-webgpu.mjs`.

## What was added

| area | what |
| --- | --- |
| `examples/` | `webgpu_volume_aurora.rs` |
| `src/nodes/reflector_node.rs` | `Reflector::virtual_camera`, `ReflectorBaseNode.getVirtualCamera( camera )` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_volume_wgsl.rs` | the glow, the mountains and the lake against three's dump, and a checksum of the mountains' positions and normals |

## What the pixels found

The first graded frame was 212 pixels off, all of them stars. `range()` hashes
the sprite's `Object3D.id`, and `GaussianBlurNode.js` makes a `_quadMesh` when
it is imported, before the page makes its camera. The port counts the seven
objects three's own modules make and leaves an addon's to the page, so
`init()` makes that one first.

## Left out

The `Inspector` panel. The example keeps its parameters as fields.
