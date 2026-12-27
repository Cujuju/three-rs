# `webgpu_materials_displacementmap`

Status: **graded, passing.** 0 of 100000 pixels differ from three.js r188's
`examples/screenshots/webgpu_materials_displacementmap.jpg` (limit 0.1%);
three's own frame on this machine also scores 0. Intel Iris Xe, Mesa 25.3.6,
wgpu on Vulkan.

Against three's own frame, dumped at 800x500 with `tools/dump-webgpu.mjs`, 2788
of 400000 pixels differ in the red channel, all but 27 of them by 1 level.
Frames two and three build nothing.

A low-polygon ninja head whose vertices a displacement map moves along their
normals, under a normal map, an ambient-occlusion map, a cube environment map
and three point lights, through an orthographic camera under damped
`OrbitControls`.

## What was added

| area | what |
| --- | --- |
| `src/materials/` | `displacement_map`, `displacement_scale`, `displacement_bias`, on every material kind and on the shadow pass's material |
| `src/addons/controls/orbit_controls.rs` | the `isOrthographicCamera` branches, and `OrbitCamera`, the cameras the controls take |
| `src/cameras/` | `OrthographicCamera::look_at` refreshes the world matrix first; the viewer's camera handle takes an orthographic one |
| `examples/` | `webgpu_materials_displacementmap.rs`, and its viewer entry |
| `tests/` | `materials_displacementmap_matches_three`, the vertex stage against three's dump; two orthographic scenarios in `addons_orbit_controls.rs`, against `OrbitControls.js` itself; the rung |

## Differences

- An `OrthographicCamera` is not a scene-graph node here, so the light the page
  adds to its camera hangs off a `Group` given the camera's transform before
  every render.
- A material's `pmrem_env` has no intensity of its own. The page's
  `envMapIntensity` is 1, which is what it is fixed at; its slider is not
  ported.
- `scene.override_material` does not carry a source material's displacement map
  (nor its `position_node`), as `Renderer.renderObject()` does. The shadow pass
  does.
