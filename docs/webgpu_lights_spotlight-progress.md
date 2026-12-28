# webgpu_lights_spotlight

**PASS: 1 of 100000 pixels differs** (0.001%, limit 0.1%). Three.js r188
itself, rendered by `tools/dump-webgpu.mjs` in Chrome on the same machine
(Intel Iris Xe, Mesa 25.3.6), also differs from the reference in 1. The port's
frame and three's local frame differ in **0** pixels under three's comparator;
at 800×500, 1744 of 400000 pixels are not equal, by at most 2 of 255.

A shadow-casting `SpotLight` projects `disturb.jpg` over a 100k-triangle PLY
statue and a ground plane, under a dim hemisphere light and
`NeutralToneMapping`.

## What was added

| area | what |
|---|---|
| `src/lights/light_object.rs` | `LightObject::{map, color_node}` and `LightColorNode` — `SpotLight.map` and `SpotLight.colorNode` |
| `src/materials/phong.rs` | `LightDesc::projection`; the projected half of `SpotLightNode.setupDirect()` in `setup_light()` |
| `src/loaders/ply_loader.rs` | `PlyLoader` |
| `examples/` | `webgpu_lights_spotlight.rs` |

The light needs no shadow to project: `gather_light_state()` already updates a
light's shadow matrices when nothing renders its map, as
`lightShadowMatrix()`'s `onRenderUpdate` does.

## What the WGSL says

`tests/nodes_light_projection_wgsl.rs` holds the light's part of `main()`
against three's module (`m03`), line by line. Two properties of three's shader
are easy to lose:

* **The shadow is built twice**, once in each arm of the `select` on the light's
  frustum, because both arms read the light's colour and neither arm's
  statements are visible to the other. Built once, ahead of the `select`, it
  would give the same picture and a different program.
* **The map is a `vec4`**, so the light's colour is a `vec4` from there to
  `directDiffuse`, whose assign takes the `xyz`.

## The page's details

* `performance.now()` is 0, so `animate()` moves the light from
  `( 2.5, 5, 2.5 )` to `( 2.5, 5, 0 )` before the first frame.
* The page's `SpotLightHelper` and `CameraHelper` are in the scene and hidden,
  as `params.helpers` is false.
* The GUI is not ported. `App` keeps the three textures its `map` control
  chooses between; assigning one to the light's `map`, or `None`, rebuilds the
  materials, since the projection is part of the program's key.
