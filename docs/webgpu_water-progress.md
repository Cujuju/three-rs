# `webgpu_water`

Status: **graded, passing.** 3 of 100000 pixels against three.js r188's
`examples/screenshots/webgpu_water.jpg` (limit 100), Intel Iris Xe, Mesa
25.3.6, wgpu on Vulkan. Three's own frame, dumped on the same machine with
`tools/dump-webgpu.mjs`, is 2 pixels from that reference, and the port's is 0
from three's. Steady frame 5.7 ms (release, the viewer headless; the best of five
runs on a machine that was also compiling, where the 0.4.0 viewer's best was
5.4 ms), 29 draw calls, 48 560 triangles. The first frame makes six more draws, which convert
the background into a cube.

The page was in three's e2e exception list (`'webgpu_water', // 1 min`) until
r188 took it out, so it had no rung before. The water's WGSL is also gated by
`tests/nodes_water_wgsl.rs` and its flow by `tests/water2_frames.rs`.

"The Night Pool" (`models/gltf/pool.glb`, Draco with WebP textures) is
scaled to a tenth. A `Water2Mesh` fills its basin 0.2 above the floor, and
four dark grey planes surround it. `moonless_golf_2k.hdr.jpg` is both the
background and `scene.environment`. The frame goes through a
`RenderPipeline`: an MRT scene pass of `output` and `emissive`, then
`bloom( emissive, 2 )` added to the beauty, then `renderOutput()` (ACES
Filmic, exposure 0.5), then FXAA.

## Reconciling with the plans

There is no scout plan. The port follows
`~/src/vendor/three.js/examples/webgpu_water.html` and
`examples/jsm/objects/Water2Mesh.js`. `tools/dump-webgpu.mjs` dumped three's
WGSL into `target/dumps/webgpu_water/` (uncommitted). The water's two stages
(`m22`, `m23`) are committed verbatim in `tests/fixtures/webgpu_water/`. No
page builds the flow-map branch, so `tools/dump-pages/water2_flow_map.html`
builds one, and its dump's `m03` / `m04` are committed beside them. The
mirror is `webgpu_mirror`'s `reflector()`. The refraction is §61's screen
read. Bloom and FXAA are the existing display nodes.

## What was added

| area | what |
| --- | --- |
| `src/addons/objects/` | `Water2Mesh` and `Water2MeshOptions`: the mesh, its six uniforms as `SettableValue`s, and `WaterNode` as a `CustomNode` whose `updateBefore` runs `updateFlow( deltaTime )` |
| `src/loaders/gltf_loader.rs` | `transmissionTexture` into `transmission_map`; `occlusionTexture.strength` into `ao_map_intensity` |
| `src/materials/` | `transmission_map` (three's `transmissionMap`), whose red channel multiplies `transmission` |
| `examples/` | `webgpu_water.rs`; a `dump_wgsl` section `water2`; a viewer entry after Ocean |
| `tests/` | the `webgpu_water` rung and its row in `steady_frame_builds_nothing`; `nodes_water_wgsl.rs` against both branches' dumps; `water2_frames.rs`, which steps `flowConfig` through a wrap and a reset and checks the refraction and the tint on the GPU |
| `tools/dump-pages/` | `water2_flow_map.html` |

`docs/nodes.md` §83 is the long form.

## What the pixels found

- **The water was too dark.** Its mean colour was (18, 20, 19) against
  three's (62, 70, 63). Three's graded frame then had no reflection (r188's
  does), so the water was only the tinted refraction of the pool's interior,
  and that interior was too dark. `pool.glb`'s `SPWallsFloorStairs` sets
  `occlusionTexture.strength` to 0, which three applies as
  `aoMapIntensity = 0`. The loader ignored the strength, so the AO map
  darkened the walls and floor. With the strength wired, the mean was
  (62, 70, 65).
- **The loader also needed `transmissionTexture`.** The `Clutter`
  material is `transmission: 1` times a texture whose red channel is 0
  almost everywhere, so only the light beams and circles transmit. Without
  the map, all of the clutter would transmit. The loader now reads it.

## Divergences that do not move a pixel

- `screenUV`, which the water reads three times, is one `nodeVarN` in the
  port and one `let nodeConstN` in three (§8). The WGSL gate inlines both.
- The parenthesised `flipX`, as for `webgpu_ocean` (§76.2).
- The Ultra HDR environment loads synchronously before the first frame. It is
  handed over as `Background::Equirectangular`, which the renderer turns into
  a cube, as three's `CubeMapNode` does.
  Upstream's `load()` callback lands asynchronously, and three's screenshot
  shows it already applied.
- The whole graph is built at construction. Upstream builds the mirror there
  and the rest in `setup()`.

## What is not ported

- `renderer.inspector` and its "Water" panel. Its four controls are the
  example's `set_color`, `set_scale`, `set_flow_x` and `set_flow_y`.
- Swappable `TextureNode` maps, optional normal maps, `color` as a
  CSS string, and `isWater` (§83.4).
