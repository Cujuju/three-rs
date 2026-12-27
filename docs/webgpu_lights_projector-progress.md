# webgpu_lights_projector

**PASS: 30 of 100000 pixels differ** (0.03%, limit 0.1%). Three.js r188 itself,
rendered by `tools/dump-webgpu.mjs` in Chrome on the same machine (Intel Iris
Xe, Mesa 25.3.6), differs from the reference in the same 30. The port's
800×500 frame and three's local frame are **byte for byte equal**.

A shadow-casting `ProjectorLight` throws a procedural caustic over a
100k-triangle PLY statue and a ground plane, under a dim hemisphere light and
`ACESFilmicToneMapping`, with its `SpotLightHelper` drawn.

## What was added

| area | what |
|---|---|
| `src/lights/light_object.rs` | `ProjectorLight`, `LightKind::Projector`, `LightObject::aspect`; `ProjectorLightNode.update()`'s clamped penumbra cosine and `shadow.aspect` |
| `src/materials/phong.rs` | `projector_attenuation()` — `ProjectorLightNode.getSpotAttenuation()` — and `sd_box()` |
| `examples/` | `webgpu_lights_projector.rs` |

`colorNode` and `map` are `SpotLight`'s: see
`docs/webgpu_lights_spotlight-progress.md`.

## What the WGSL says

`tests/nodes_light_projection_wgsl.rs` holds the light's part of `main()` and
the body of `sdBox` against three's module (`m03`). The attenuation is a var
set to 0, then an `if` on the clip-space `w`, both ahead of the shadow: it is
computed before the light's colour is read. The shadow matrix is applied again
for the projected coordinate, as three does, rather than shared with it.

## Divergences

- **`shadow.aspect` is set before the shadow map is drawn.** Three sets it in
  the light node's `update()`, after, so an aspect changed while the page runs
  reaches a cast shadow one frame later there. The page never changes it.
- **The GUI's `video` type is not ported**: it needs a `VideoTexture`. `App`
  keeps what the other two types switch between. For `texture`, set the light's
  `color_node` to `None` and its `map` to `map_texture`; for `procedural`, the
  reverse with `caustic_effect`.
