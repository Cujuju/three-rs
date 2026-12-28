# `webgpu_performance`

Status: **graded.** The port differs from three.js r188's own
`examples/screenshots/webgpu_performance.jpg` in 38 of 100000 pixels (0.038%);
three itself differs from it in 37 here. The limit is 0.1%. Intel Iris Xe, Mesa
25.3.6, wgpu on Vulkan.

A glTF dungeon lit by an environment map alone, with `Object3D.static` set on
every mesh.

## What was added

| area | what |
| --- | --- |
| `src/core/object3d.rs` | `Object3D::is_static`, for `static`, which is a keyword in Rust |
| `src/loaders/object_loader.rs` | `static` read from the JSON |
| `src/renderer/mod.rs` | `needs_refresh()`, for `NodeMaterialObserver.needsRefresh()` |
| `src/materials/mod.rs` | `has_node()`, for `NodeMaterialObserver.containsNode()` |
| `src/materials/physical.rs` | `multi_bounce_occlusion()` multiplies in three's order |

## What a static draw skips

From its second draw on, a static object's geometry is not checked for new
attribute versions, its instance attributes are not uploaded and its object
uniforms are not evaluated or written. The render group's uniforms, the
pipeline and the draw range are still the frame's, so the camera moves.

It is refreshed all the same when its material holds a node, when it is a
skinned mesh, when a pass writes velocity, when the output target is not the
last one, and when its material has a new version. These are three's cases.

## What is gated

| what | where |
| --- | --- |
| the frame against three's screenshot | `webgpu_performance` in `tests/e2e/main.rs` |
| nothing built or uploaded from the second frame on | the steady-frame strip of the same file |
| both of the page's programs against three's dumps | `tests/nodes_performance_wgsl.rs` |
| what a change to a static object does, case by case | `tests/renderer_static.rs` |
| `static` in a scene file | `tests/object_loader.rs` |

## Divergences

- **A draw that is not static is always refreshed.** Three compares each object
  with what it drew last and skips the equal ones. The pixels are the same.
- `DynamicDrawUsage` on an instance attribute, which three refreshes even on a
  static object, has no counterpart: the port's attributes have no usage.
- `renderer.compileAsync()` has no counterpart. Pipelines are made on the first
  draw.
- `LoadingScreen` and `Inspector` are HTML and are not ported. `set_static()`
  is the inspector's one option.
