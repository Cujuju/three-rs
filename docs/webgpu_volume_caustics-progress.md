# `webgpu_volume_caustics`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame on this machine is also
0 off. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A glass duck under a spot light. The duck's `castShadowNode` draws its caustics
into the colour of a transmitted shadow, in half floats because they are
brighter than one. The floor and a box of fog are lit through it. The fog is
marched in a pass of its own at half size, denoised, bloomed and added to the
scene.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 |
| this port vs the same JPEG | 0 of 100000 |
| this port vs three's frame here, 800x500, any difference at all | 296 of 400000, none by more than 1 level |

## What was added

| area | what |
| --- | --- |
| `src/lights/light_shadow.rs` | `LightShadow::map_type`, three's `shadow.mapType`; the renderer makes a transmitted shadow's colour in it |
| `src/loaders/object_loader.rs` | `mapType` in a light's `shadow` |
| `src/nodes/tsl.rs`, `builder.rs` | `normal_view()` made before the material reads its side in the build (`docs/nodes.md` section 68.9) |
| `examples/` | `webgpu_volume_caustics.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_volume_wgsl.rs` | against three's dump: the duck's shadow from both sides (`m02`, `m03`), the duck from both sides up to its emissive colour (`m07`, `m08`), and the fog (`m10`) |

## What the pixels found

The first graded frame was 260 pixels off, all in the duck: its back faces had
no emissive colour. Three draws a double-sided transmissive mesh twice, back
then front, and `normalView` faces the camera in both. The port's was fixed
when the example made the graph, before there was a material to read a side
from.

## Not checked

- The duck's shader after its emissive colour is not gated. It binds the
  specular intensity and the light's position twice each where three binds them
  once, and writes one commutative product the other way round.
- Only the first frame was compared with three's. The duck turns after it.

## Left out

The `Inspector` panel; the example keeps its parameters as fields. The page
also loads `hardwood2_diffuse.jpg` and never uses it, so the example does not.
