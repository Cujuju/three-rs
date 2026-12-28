# `webgpu_shadowmap_csm`

Status: **green.** 56 of 100000 pixels against r188's screenshot, threshold 0.1%.
three.js itself scores the same 56 on this machine, and the port's full-size
frame equals three's own in every pixel. Intel Xe, wgpu on Vulkan. Frames 2 and
3 build nothing.

Forty pairs of boxes run away from the camera down a dark floor, under one
`DirectionalLight` whose shadow is four cascades of 2048²:

```js
csm = new CSMShadowNode( csmDirectionalLight, { cascades: 4, maxFar: 1000, mode: 'practical' } );
csmDirectionalLight.shadow.shadowNode = csm;
```

## What was added

| area | what |
| --- | --- |
| `src/lights/shadow_base_node.rs` | the `ShadowBaseNode` trait and `LightShadow::shadow_base_node` |
| `src/renderer` | `render_shadows` also draws the maps of the lights such a node returns |
| `src/materials/phong.rs` | `ShadowMap::Base` |
| `src/nodes` | `uniform_array_render`: a live `uniformArray` in the render group, under a name |
| `src/addons/csm/` | `CsmShadowNode`, `CsmFrustum`, `CsmHelper` |

`docs/nodes.md` §102 has the design and the divergences.

## What the pixels do not find

The first graded frame had no shadows at all and was 115 pixels off, 15 over the
limit: the shadows fall on a floor that is nearly black already. A change that
loses one or two cascades would pass the rung. These hold it instead:

* `tests/nodes_csm_wgsl.rs` compares the shadow's shader with three's.
* `tests/renderer_shadowmap_csm.rs` counts the pixels `castShadow = false`
  lightens, turns each cascade off in turn, and runs `fade`, `uniform` splits,
  the orthographic camera, a resize and the helper.

Three views the page does not open with were also compared with three's own
frame, from edited copies of the page given to `tools/dump-webgpu.mjs --html`:
`csm.fade = true`, the orthographic camera, and the helper seen from outside the
frustum. All three are equal in every pixel.

The page's lil-gui panel is not ported.
