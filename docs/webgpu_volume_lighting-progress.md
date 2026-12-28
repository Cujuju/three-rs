# `webgpu_volume_lighting`

Status: **green.** 4 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame on this machine is also
4 off. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. Steady frame 20 to 47 ms
(debug).

A box of drifting smoke lit by a point light and by a spot light that projects
a picture, with a teapot's shadow cut out of both beams. The box is on layer 10
and is marched by a `VolumeNodeMaterial` in a quarter-size pass with no depth
buffer, which stops its rays at the scene pass's depth. That pass is blurred
and laid over the scene.

## Reconciling with the plans

There is no scout plan. The page follows
`examples/webgpu_volume_lighting.html` at r188, with three's WGSL dumped by
`tools/dump-webgpu.mjs` (uncommitted).

## What was added

| area | what |
| --- | --- |
| `examples/` | `webgpu_volume_lighting.rs` |
| `src/renderer/pass.rs` | `PassOptions::depth_buffer`, `options.depthBuffer` |
| `src/nodes/display/bayer.rs` | `bayer16`'s image arrives a frame late, as three's does |
| `src/nodes/builder.rs`, `src/renderer/` | a shadow matrix read before any `ShadowNode` has updated it |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_volume_wgsl.rs` | the volume and surface fragments against three's dump, and a checksum of the noise volume |
| `tests/renderer_first_frame_order.rs` | the two first-frame rules, in the arrangements the page does not cover |

`VolumeNodeMaterial`, `SpotLight.map` and `bayer16` itself landed with
`webgpu_volume_fire`.

## What the pixels found

The first graded frame was 2109 pixels off, with matching WGSL. Both causes are
values three has not brought up to date when it draws its first frame.

**`bayer16`'s image is not there yet.** Three makes the texture while the
material builds, inside the first `render()`, so its PNG cannot have decoded
before that frame is drawn. It reads a 1 x 1 default texture, zero, and the
march starts undithered. The port holds zeros until the second frame that
draws with the texture. In a browser the image takes as long as it takes: three
frames in one run here. The port's delay is always one frame.

**The teapot is lit by the spot light's white, not its picture.**
`ShadowNode.updateBefore()` updates `light.shadow.matrix`, and three runs it
for the first item drawn that has one. The teapot casts and does not receive,
so it has no `ShadowNode`, and it is drawn before the floor, which does. It
projects the map through last frame's matrix. On frame one that is the
identity, which puts the teapot outside the picture. The port renders every
shadow before the pass, so it now keeps the previous matrix for such draws. A
later draw sharing their render group refreshes it, as in three.

## The moving page

Run by hand on a clock stepping 1/30 s, one sample each; no test repeats this.

| frame | pixels over, of 100000 |
| --- | --- |
| 2, 5 | 1892, 1801: three's `bayer16` image had not decoded |
| 8, 12, 20, 60 | 0 |

## Left out

The `Inspector` panel. The example keeps its parameters as fields.
