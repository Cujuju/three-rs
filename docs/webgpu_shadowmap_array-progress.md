# `webgpu_shadowmap_array`

Status: **green.** 1 of 100000 pixels against r188's screenshot, threshold 0.1%.
three.js itself scores the same 1 on this machine, and the port's full-size
frame equals three's own in every pixel. Intel Xe, wgpu on Vulkan.

A sun over scattered instanced, batched and plain meshes. Its shadow is a
`TileShadowNode`: two by two maps of 4096², the layers of one depth array
texture, drawn by one render through an `ArrayCamera`:

```js
const tsm = new TileShadowNode( dirLight, { tilesX: 2, tilesY: 2 } );
dirLight.shadow.shadowNode = tsm;
```

## What was added

| area | what |
| --- | --- |
| `src/textures/depth_texture.rs` | `DepthTexture::new_array`, `TextureCompareFunction` |
| `src/nodes` | `SampleMode::CompareLayer`, `tsl::shadow_map_compare_layer` |
| `src/lights/shadow_base_node.rs` | `depth_array`, `ShadowReferences`, `setup_shadow_coord`, `setup_shadow_filter` |
| `src/renderer` | array depth targets: a pass per layer, a sub-camera per pass |
| `src/objects/batched_mesh.rs` | `BatchCamera::sub_cameras` |
| `src/addons/shadows/` | `TileShadowNode`, `TileShadowNodeHelper` |

`docs/nodes.md` §102.4 has the design and the divergences.

## What the pixels do not find

The screenshot is of the first frame. The helper joins the scene after it, so no
graded pixel shows the helper. Two more frames were compared with three's own,
from edited copies of the page given to `tools/dump-webgpu.mjs --html`: the
second frame, with the helper, and the first under `PCFShadowMap`. Both are equal
in every pixel.

`tests/renderer_shadowmap_array.rs` checks what can be checked without three:
that the shadow is there, that it stays put when it is divided differently, and
that the helper shows four different maps.

## Frames

Frame 2 builds the helper. Frame 3 builds nothing and uploads two textures: the
batch of trees writes its indirect texture for the tiles and again for the
camera, as in three.
