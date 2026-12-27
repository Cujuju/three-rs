# `webgpu_materials_lightmap`

Status: **graded, passing.** 0 of 100000 pixels differ from three.js r188's
`examples/screenshots/webgpu_materials_lightmap.jpg` (limit 0.1%); three's own
frame on this machine also scores 0. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan.

Against three's own frame, dumped at 800x500 with `tools/dump-webgpu.mjs`, 2301
of 400000 pixels differ in the red channel, every one by 1 level. Frames two
and three build nothing.

One mesh of three Phong materials, read by `ObjectLoader`: a baked light map on
the second uv set, and one texture as both bump and specular map. A directional
light, a gradient sky dome and `OrbitControls`.

## What was added

| area | what |
| --- | --- |
| `src/materials/` | the built-in flows apply `light_map` (on every kind three gives one) and `specular_map` (Phong, and Basic's environment reflection) |
| `src/loaders/object_loader.rs` | `ObjectLoader`; its module docs list what it reads |
| `src/loaders/buffer_geometry_loader.rs` | `groups` |
| `examples/` | `webgpu_materials_lightmap.rs`, and its viewer entry |
| `tests/` | `materials_lightmap_matches_three`, the fragment stage against three's dump; `object_loader.rs`, over the page's file and small documents; the rung |

## Differences

- A material is a value here, so the loader gives each object its own copy of
  a material that several name. This page has one object.
- What `ObjectLoader` does not read is an error naming it, where three draws
  it: cameras, scenes, skinned, instanced and batched meshes, animations, cube
  and data textures, and the material settings with no field here.
- The page's GUI slider, every material's `light_map_intensity`, has no host.
