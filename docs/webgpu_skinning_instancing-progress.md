# `webgpu_skinning_instancing`

Status: **green.** 29 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. Steady frame about 17 ms (debug), 5 draw calls, 843185 triangles.

Thirty Michelles from one glTF `SkinnedMesh`. The page sets `isInstancedMesh`,
`instanceMatrix` and `count` on it by hand ("TODO: Resolve this hack"), so one
skeleton poses every copy and the instance matrix places each. The material's
colour and metalness mix towards a `range()` of the instance with
`oscSine( time * .1 )`. Two point lights, one of them on the camera, a black
ground plane, and a `gaussianBlur()` of the scene pass whose direction is the
pass's linear depth through `remapClamp( .15, .3 )`.

## Reconciling with the plans

There is no scout plan. The rung follows
`examples/webgpu_skinning_instancing.html` at r188, and three's WGSL was dumped
by `tools/dump-webgpu.mjs` into `target/dumps/webgpu_skinning_instancing/`
(uncommitted). Three's own frame on this machine is the same 29 pixels of
100000 off its reference, and the port's 800 x 500 frame and three's have
identical RGB in every pixel.

## What was added

| area | what |
| --- | --- |
| `src/objects/skinned_mesh.rs` | `SkinnedMesh.instance_matrix`, the page's hand-set `instanceMatrix` |
| `src/objects/payload.rs` | `is_instanced_mesh()`, `instance_matrix()` and `count()` answer for such a skin |
| `examples/` | `webgpu_skinning_instancing.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_display_wgsl.rs` | `skinned_instances_match_three` over `m00` and `m01`, `depth_directed_gaussian_blur_matches_three` over `m05` and `m06` |
| `tests/objects_skinned_mesh.rs` | `instance_matrix_makes_a_skin_an_instanced_mesh` |

`setupPosition()` already ran the skin before the instance, and the blur
already took a node for its direction.

## What the pixels found

Nothing to chase in the graded frame. It does not see the `range()` values:
`oscSine( 0 )` is zero, so every copy is white with no metalness. Two things
stand in for it.

- The fragment stage has three's `range()` arithmetic, under test.
- `range()` hashes `Object3D.id`. A dump with the materials named after their
  mesh's id shows three's Michelle is object 86, and the example takes the ids
  the port does not otherwise use so that its skin is 86 too.

`Skeleton.update()` marks the bone texture for upload every frame, in three.js
and here, so the steady frame uploads one texture and builds nothing else.

## What is not ported

- `renderer.inspector` draws nothing into the canvas.
