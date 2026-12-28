# `webgpu_caustics`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame on this machine is also
0 off. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. Steady frame 17 to 21 ms
(debug).

A golden glass duck under a spot light. Its `castShadowNode` draws the caustics
into the colour of a transmitted shadow, in half floats because they are
brighter than one, and the wooden floor is lit through it.

## Reconciling with the plans

There is no scout plan. The page follows `examples/webgpu_caustics.html` at
r188, with three's WGSL dumped by `tools/dump-webgpu.mjs`. Kam's pull request
#367 ported it to an earlier three.js, with `LightShadow.mapType`, the asset
list and the test of the controls that this port takes over.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 |
| this port vs the same JPEG | 0 of 100000 |
| this port vs three's frame here, 800x500, any difference at all | 29004 of 400000, none by more than 1 level |

The one-level differences are spread over the wooden floor and the duck in
front of it. The two decoders of the floor's JPEG, zune-jpeg here and
libjpeg-turbo in the browser, differ by a level on other pages
(`docs/nodes.md` section 8), and that would look like this. It was not
measured on this texture.

## What was added

| area | what |
| --- | --- |
| `examples/` | `webgpu_caustics.rs` |
| `src/lights/light_shadow.rs` | `LightShadow::map_type`, three's `shadow.mapType` |
| `src/materials/` | `cast_shadow_position_node`, which the page sets to `positionLocal` |
| `src/nodes/builder.rs` | the material's side and flat shading are in scope while its shader is built, so a `normal_view()` in the body of an `Fn()` faces the right way |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_volume_wgsl.rs` | the duck's shadow against three's dump: its vertex stage and both of its sides (`m01` to `m03`) |

## What the shaders found

Three draws a double-sided transmissive mesh twice, back faces then front
faces, and its shadow the same way. The port ran the body of an `Fn()` with no
side in scope, so the shadow's back faces had the unflipped normal, whose `z`
is negative there. The power of a negative number has no value.

## Not checked

- Only the first frame was compared with three's. The duck turns after it.
- The glass pane is not on the reference frame. A test shows that it casts a
  shadow of its own, not that the shadow is three's.
- The duck's own shader and the floor's are gated by their pixels, not as text.

## Left out

The `Inspector` panel. The example keeps its parameters as fields and
functions.
