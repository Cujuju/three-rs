# `webgpu_loader_gltf_dispersion`

Status: **green.** 1 of 100000 pixels against r188's screenshot, threshold
0.1%, which is what three.js itself scores on this machine. Of the full-size
frame's 400000 pixels 91 differ from three's own, none by more than 1. Intel Xe,
wgpu on Vulkan.

`DispersionTest.glb` under `pedestrian_overpass_1k.hdr`: a grid of glass prisms
in front of a cloth. The index of refraction changes along one axis and the
dispersion, 0 to 5, along the other.

## What was added

| area | what |
| --- | --- |
| `src/materials/transmission.rs`, `node_material.rs` | `dispersion`, `dispersionNode` and the loop over three indices, `docs/nodes.md` §108 |
| `src/nodes/tsl.rs` | `dispersion`, `material_dispersion()` |
| `src/loaders/gltf_loader.rs` | `KHR_materials_dispersion` |
| `src/loaders/object_loader.rs` | `dispersion` in a material's JSON |

## Divergences

* `PMREMNode.updateBefore()` is `App::environment.update()`, called before the
  frame is rendered.
* `textureBicubicLevel`'s arithmetic is laid out per level, not as one `vec4`
  for the two (`docs/nodes.md` §96).

## Checked

* `tests/nodes_transmission_wgsl.rs` compares the loop, statement by statement,
  and the `vec4` it ends in with three's dump, less the bicubic filter's own
  lines.
* `tests/gltf_loader.rs` reads the grid's five dispersions.

## Frames

Frames 2 and 3 build and upload nothing.
