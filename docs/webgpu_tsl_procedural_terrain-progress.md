# `webgpu_tsl_procedural_terrain`

Status: **graded, passing.** 0 of 100000 pixels against three.js r188's
`examples/screenshots/webgpu_tsl_procedural_terrain.jpg` (limit 100), Intel
Iris Xe, Mesa 25.3.6, wgpu on Vulkan. Three's own frame, dumped on the same
machine with `tools/dump-webgpu.mjs`, is also 0 from that reference. A steady
frame is 5 draw calls and 1 001 987 triangles (the 500 x 500 terrain twice,
once into the shadow map) and builds nothing.

A `PlaneGeometry( 10, 10, 500, 500 )` with its `uv` and `normal` deleted is
displaced by `positionNode`: a warped position, three octaves of
`mx_noise_float` in a `float` `Loop`, squared with its sign kept. The same
`Fn` is evaluated at two neighbours for the normal, which goes to the fragment
stage in one `varying( vec3() )`; the displaced position goes in another, and
`colorNode` picks sand, grass, rock or snow from the two. One directional light
casts the terrain's shadow on itself, a transmissive `MeshPhysicalMaterial`
plane is the water, and `pedestrian_overpass_1k.hdr` is the blurred background
and the environment.

## Following the page

`~/src/vendor/three.js/examples/webgpu_tsl_procedural_terrain.html`, statement
for statement. The WGSL of the terrain (`m13`, `m14`) and of its shadow pass
(`m11`) is gated by `tests/nodes_terrain_wgsl.rs` against three's text in
`tests/fixtures/webgpu_tsl_procedural_terrain/`. The page's
drag, which moves the noise under the pointer through the `offset` uniform, is
`pointer_move` / `pointer_down` / `pointer_up` in the example and is exercised
by `tests/renderer_procedural_terrain.rs`. A page port of this example was
first proposed by an outside contributor in PR #367, against an earlier
three.js; the drag test follows the one there.

## What it found

**A displaced caster cast its shadow from where it was not.**
`Renderer.renderObject()` gives any override material the source material's
`positionNode`. The port's `shadow_material_for()` never did, so every shadow
map was drawn from the undisplaced geometry. No graded page had both a
`positionNode` and a cast shadow until this one, where the terrain's shadow
map was a flat plane and the hills shaded nothing: 1240 pixels before the fix,
0 after it.

## Not ported

- The Inspector GUI. The values it edits are `App::uniforms`.
- The cursor style `drag.update()` sets.
- The viewer drives the orbit controls but does not forward the pointer to the
  page's drag.
- `material.castShadowPositionNode`, which would replace `positionNode` in the
  shadow pass, has no counterpart in the port. The page does not use it.
