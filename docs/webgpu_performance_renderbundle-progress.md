# `webgpu_performance_renderbundle`

Status: **graded.** The port differs from three.js r188's own
`examples/screenshots/webgpu_performance_renderbundle.jpg` in 5 of 100000
pixels (0.005%); three itself differs from it in 5 here. The limit is 0.1%.
Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

4000 toon meshes, each with a material of its own, and an instanced mesh, below
one `BundleGroup`.

## What was added

| area | what |
| --- | --- |
| `src/objects/bundle_group.rs` | `BundleGroup`, with `set_needs_update()` and `version()`; static when made |
| `src/renderer/render_list.rs` | the render list's bundles, for `RenderList.pushBundle()`: the walk stops at the group, and `project_bundle()` walks below it |
| `src/renderer/bundles.rs` | `resolve_bundles()` and `record_bundles()`, for `Renderer._renderBundle()` and the backend's `beginBundle()`, `finishBundle()` and `addBundle()` |
| `src/renderer/mod.rs` | `needs_refresh()` takes a bundle's version, and the draws of a bundle share a render group |

## What a bundle saves

A group is walked, culled and sorted when it is new or has a new version, once
per camera and output. Its draws are encoded into a `wgpu::RenderBundle`, which
the pass executes after its other draws. On this page's second frame the scene
pass is that one bundle: nothing is built, no geometry and no object uniform is
uploaded, and the camera goes up once per program and not once per mesh.

A transform or a setting changed below a static group is not seen until
`set_needs_update()`, or until `is_static` is `false`, as in three.

## What is gated

| what | where |
| --- | --- |
| the frame against three's screenshot | `webgpu_performance_renderbundle` in `tests/e2e/main.rs` |
| nothing built or uploaded from the second frame on, in one draw call | the steady-frame strip of the same file |
| both of the page's programs against three's dumps | `tests/nodes_performance_wgsl.rs` |
| what is recorded and what is replayed, case by case, and a lit, shadowed scene that is the same below a `Group` | `tests/renderer_bundle.rs` |
| the walk stopping at the group | `src/renderer/render_list.rs` |

## Divergences

- **Each draw of a replayed bundle is still resolved on the CPU**, and the
  bundle is recorded again when one comes out different. Three skips a bundled
  object that needs no refresh, and keeps replaying what it recorded. So a new
  program or a grown buffer below a static group is picked up here without
  `set_needs_update()`, and a replayed frame costs more than three's: 150 ms in
  a debug build for this page's 4001 draws.
- A bundle below a `ClippingGroup` is walked every frame.
- An `ArrayCamera`'s draws and one with a stencil reference are drawn one by
  one: a bundle cannot hold a viewport or a stencil reference. Three records
  them regardless.
- An occlusion test below a bundle group is ignored, without three's warning.
- `renderer.compileAsync()` has no counterpart, and `Inspector` is HTML and is
  not ported. `set_dynamic()` is its `dynamic` option.
