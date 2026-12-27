# `webgpu_materials_sss`

Status: **green.** 24 of 100000 pixels (0.024%) against three.js r188's
reference, limit 0.1%. three's own frame on the same machine is 24 off too, and
the two 800x500 canvases differ in 94 pixels, each by one level. Intel Iris Xe,
Mesa 25.3.6, wgpu on Vulkan. 4 draw calls with the output quad, 30563
triangles. No frame after the first builds or uploads anything.

The Stanford bunny in a `MeshSSSNodeMaterial`, tinted by a baked thickness map,
under an ambient light, a weak directional light and two decay-free point
lights on small spheres.

## What was added

| area | what |
| --- | --- |
| `src/materials/` | the `thickness_*_node` fields of a physical material and the scattering term, `MeshSSSNodeMaterial` (`docs/nodes.md` §99) |
| `src/loaders/fbx_loader.rs` | `FbxLoader`, for ASCII files with static meshes |
| `tests/fbx/gen.mjs`, `tests/loaders_fbx.rs` | three's own `FBXLoader` as the oracle, on the bunny and on synthetic files |
| `tests/nodes_display_wgsl.rs` | `materials_sss_matches_three`, against three's fragment module for the bunny |

## What `FbxLoader` refuses

The bunny is an ASCII file with one mesh and an untextured material. Binary
files, skins and morph targets, animation, NURBS curves, cameras, lights, bones
and textured materials are errors that say which it was.
