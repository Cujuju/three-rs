# `webgpu_instancing_morph`

Status: **ported, not graded.** Three.js itself fails its own reference for
this page on this machine: 1891 of 100000 pixels, over the 100 the 0.1% limit
allows. The port scores the same 1891, and its 800 x 500 frame has three's own
RGB in every one of the 400000 pixels. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. Steady frame 5 draw calls, 3022851 triangles, nothing created and, with
the clock pinned, no texture uploaded.

1024 horses in one `InstancedMesh`, each at its own time of one morph clip. Each
frame samples the clip 1024 times and writes the influences into a row of
`morphTexture`, which the scene pass and both shadow cascades read. The light is
a `SunLight`, whose shadow follows the camera.

## Reconciling with the plans

There is no scout plan. The rung follows
`examples/webgpu_instancing_morph.html` at r188, and three's WGSL was dumped by
`tools/dump-webgpu.mjs` into `target/dumps/webgpu_instancing_morph/`
(uncommitted).

## What was added

| area | what |
| --- | --- |
| `src/objects/instanced_mesh.rs` | `set_morph_at()`, `get_morph_at()`, `morph_texture()` |
| `src/nodes/morph.rs`, `src/nodes/velocity.rs` | influences read from `morphTexture` at the instance's row, and the previous frame's |
| `src/renderer/mod.rs` | morph targets in the planar and point shadow passes; `draw_shadow_map()`, called once per cascade |
| `src/lights/light_object.rs` | `SunLight`, also at `addons::lights::SunLight` |
| `src/lights/sun_light_shadow.rs` | `SunLightShadow`: the split, the fit, the texel snapping and the atlas matrices |
| `src/materials/phong.rs` | `SunLightNode` and `SunShadowNode` |
| `examples/` | `webgpu_instancing_morph.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tools/sun_light_reference.mjs`, `tests/lights_sun_light.rs` | the cascades against three's own class run under node |
| `tests/nodes_display_wgsl.rs` | `instanced_morph_matches_three` over both vertex stages, `sun_light_matches_three` over both lit fragment stages |
| `tests/renderer_instancing_morph.rs`, `tests/renderer_sun_light.rs` | rows drawn and cast independently; each cascade shadows its own depths |

## What the pixels found

Nothing: the first frame drawn was three's.

## What is not ported

- `three.js` sets `morphTexture.needsUpdate` every frame. `set_morph_at()` marks
  the texture dirty only when a value moves, so a paused page uploads nothing.
- `SunLight.registerNode( SunLightNode )` has no counterpart: the port knows
  every light's node.
- `renderer.inspector` draws nothing into the canvas.
