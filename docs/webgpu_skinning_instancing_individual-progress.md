# `webgpu_skinning_instancing_individual`

Status: **ported, not graded.** Three.js itself fails its own reference for
this page on this machine: 140 of 100000 pixels, over the 100 the 0.1% limit
allows. The port scores the same 140, and its 800 x 500 frame has three's own
RGB in every one of the 400000 pixels. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. Steady frame 5 draw calls, 1688347 triangles, nothing created and no
texture uploaded.

Thirty Michelles, each at its own time of the clip and with its own build. Each
frame poses the one skeleton thirty times, copies each pose's bone matrices into
a storage buffer, and runs one kernel that skins every vertex of every instance.
The mesh drawn is a plain `Mesh` with a `count` whose `positionNode` and
`normalNode` read the kernel's output. The ground is a `ShadowNodeMaterial`.

## Reconciling with the plans

There is no scout plan. The rung follows
`examples/webgpu_skinning_instancing_individual.html` at r188, and three's WGSL
was dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_skinning_instancing_individual/` (uncommitted).

## What was added

| area | what |
| --- | --- |
| `src/materials/lighting_model.rs` | `ShadowMaskModel`, and the light's shadow node on `DirectLightData` |
| `src/materials/mod.rs` | `ShadowNodeMaterial`, `MeshBasicNodeMaterial::shadow()` |
| `src/materials/node_material.rs` | the shadow pass takes the caster's `positionNode` |
| `src/renderer/mod.rs` | `write_storage_buffer()`, a storage attribute's `needsUpdate` |
| `examples/` | `webgpu_skinning_instancing_individual.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_display_wgsl.rs` | `computed_instanced_skinning_matches_three` over the kernel and both vertex stages, `shadow_mask_matches_three` over the ground |
| `tests/renderer_skinning_instancing_individual.rs` | the kernel's output against the same skinning done on the CPU |
| `tests/renderer_shadow_mask.rs` | the mask follows a light's visibility, not its energy |

## What the pixels found

The first frame was 2558 pixels off with no shadows on the ground: the shadow
material never took the caster's `positionNode`, so the depth pass drew the
unskinned source thirty times over at the origin. With it the frame is three's.

`webgpu_shadowmap` is the other page whose caster has a `positionNode`. Its
rung is unchanged at 7 pixels.

## What is not ported

- `castShadowPositionNode` and `maskShadowNode`, which this page does not set.
- `renderer.inspector` draws nothing into the canvas.
