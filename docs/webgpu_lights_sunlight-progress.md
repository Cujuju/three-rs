# `webgpu_lights_sunlight`

Status: **graded, passing.** 0 of 100000 pixels differ from three.js r188's own
`examples/screenshots/webgpu_lights_sunlight.jpg`, and three.js itself differs
by 0 on this machine. The 800 x 500 frame has three's own RGB in every one of
the 400000 pixels, and so has the frame with `show cascades` on, against three's
page with that switch on. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. A steady frame is 9 draw calls and 6495 triangles, and builds nothing.

An avenue of posts and towers from up close to a kilometre away, under one
`SunLight` whose two shadow cascades share an atlas. The sky lights the scene
through a PMREM of itself, and the fog takes the horizon's colour.

## Reconciling with the plans

There is no scout plan. The rung follows
`examples/webgpu_lights_sunlight.html` at r188, and three's WGSL was dumped by
`tools/dump-webgpu.mjs` into `target/dumps/webgpu_lights_sunlight/`
(uncommitted). `SunLight`, `SunLightShadow`, `SunLightNode` and `SunShadowNode`
came with `webgpu_instancing_morph` and needed no change.

## What was added

| area | what |
| --- | --- |
| `src/nodes/tsl.rs` | `shadow_cascade_data()` made public, for the page's cascade tint |
| `examples/` | `webgpu_lights_sunlight.rs`, with the GUI's five parameters as methods of `App` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_display_wgsl.rs` | `sun_light_under_an_environment_matches_three`: the ground's fragment stage against the dump |
| `tests/e2e/main.rs` | the rung, its steady frame, and `lights_sunlight_settings_change_the_frame` over every GUI control |

## `show cascades`

The page tints the output by cascade before the scene's fog, by setting
`scene.fogNode` to a node that returns the whole fogged output. The port's
`FogNode` is a colour and a factor, so the tint is `fog( tinted and fogged
colour, 1 )`. It reads `scene.fog`'s own uniforms, so the sun's controls still
move the fog colour while the tint is on, as three's `reference()`s do.

The page reaches the cascades with `reference( '_cascadeData', 'vec4',
sunLight.shadow )`. The port's uniforms name a light by its place among the
scene's visible lights, so `shadow_cascade_data( 0, i )` is the page's sun
because it is the only light. A page with more lights has to count.

## What is not ported

- `updateSun()` disposes of the last PMREM target and makes another of the same
  kind. The port draws into the one it has, so the programs that read it stay.
- `renderer.inspector` draws nothing into the canvas.
