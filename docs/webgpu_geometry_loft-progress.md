# `webgpu_geometry_loft`

Status: **graded.** The port differs from three.js r188's own
`examples/screenshots/webgpu_geometry_loft.jpg` in 2 of 100000 pixels (0.002%);
three itself differs from it in 2 here. The limit is 0.1%. Intel Iris Xe, Mesa
25.3.6, wgpu on Vulkan.

Fifty-one lofted meshes on a turning floor: a coffee set, a vase, a shell, a
star, a ribbon, a tube, a pumpkin, a mushroom and a goblet on nine marble
pedestals, inside a rope barrier and a curtain. Seventeen procedural
`MeshStandardNodeMaterial`s, one directional light with a 4096² PCF shadow map,
and the room environment at 0.4. The page loads no asset.

## What was added

| area | what |
| --- | --- |
| `src/addons/loft_geometry.rs` | `LoftGeometry`: open and closed sections, start and end caps, uvs by arc length, and normals averaged across the seam |
| `src/nodes/tsl.rs` | `with_material_side()` is public, for a `normalNode` a page builds from `normalView` (`docs/nodes.md` §68.3) |

The page's two switches are `App::set_sections`, which shows about twenty of the
rings each loft was skinned through in place of the meshes, and
`App::set_wireframe`.

## What is gated

| what | where |
| --- | --- |
| the frame against three's screenshot | `webgpu_geometry_loft` in `tests/e2e/main.rs` |
| nothing built from the second frame on | the steady-frame strip of the same file |
| all seventeen materials, both stages, against three's dump | `tests/nodes_geometry_loft_wgsl.rs` |
| the geometry's four arrays against three's, open and capped, and what it does with bad sections | `tests/addons_loft_geometry.rs` |
| both switches, there and back | `tests/renderer_geometry_loft.rs` |

## Notes on the page

- The bump maps do nothing, in three as here. `BumpMapNode` differences its
  height by moving the uv of the texture reads in it. These heights are noise
  of the position and sines of `uv()`, with no texture read, so all three
  evaluations are one value and the gradient is zero.
- `envMapIntensity` on the marble and the metals does nothing either: three
  reads it only for a material with an `envMap` of its own, and takes
  `scene.environmentIntensity` for these.

## Divergences

- `geometry.parameters` has no counterpart, so the page keeps each loft's rings
  beside its geometry.
- `BumpMapNode` gives a wireframe its normal back when it is built. The port
  has built the node before the switch is turned, so `App::set_wireframe` takes
  the bump maps off and puts them back.
- `Inspector` is HTML and is not ported.
