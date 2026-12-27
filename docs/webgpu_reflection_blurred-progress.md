# webgpu_reflection_blurred

Branch `r188c-reflection`.

**Green at 89 pixels of 100000** (limit 0.1%) against three.js r188, whose own
frame also scores 89 on this machine. The port's full-size frame differs from
three's by at most 3 of 255, in 7 of 400000 pixels by more than 1. 8 draw
calls, 60197 triangles.

## What the score covers

Michelle, at her first keyframe, and a uv-grid plane over a floor that mirrors
them through `reflector( { resolutionScale: .5, depth: true, bounces: false } )`.
`hashBlur()` takes forty premultiplied taps of the reflection, each masked by
the reflection's depth. The rings on the floor are also the point light's
`colorNode`. The graded frame is the first one, at time 0. The rung asserts that
the reflector's target is 400×250 on the 800×500 page.

`tests/nodes_reflection_wgsl.rs` compares the example's materials with three's
dump:

| test | fixture | dump |
|---|---|---|
| `blurred_floor_matches_three` | `floor.vertex.wgsl`, `floor.fragment.wgsl` | `m07`, `m08` |
| `blurred_background_matches_three` | `background.fragment.wgsl` | `m01` |

The floor's fragment is compared line by line up to the lighting, and as a set
of lines through to its output, since the port zeroes each light accumulator
later than three does.

## What the page needed

- **`light.colorNode`**, which replaces the light's `color * intensity`.
- **The reflector's depth**, and a reflector without bounces rendering once a
  frame (`docs/nodes.md` §55.5).

**The grade does not see the background.** `scene.backgroundNode` reads
`normalWorld`, which three resolves inside the skybox's `BackSide` material.
Built where the page builds it, the port's gradient was upside down, and the
floor reflected it: up to 32 of 255 over half the frame, yet still 89 pixels,
because every one of those differences is under the grader's per-pixel
threshold. The example defers the node in an argument-less `Fn` call, as
`webgpu_portal` does, and the WGSL gate holds it there.

## Divergences

- A texture's size has one var in three and one for each read here.

## Left out

- `SpotLight.colorNode`, which three calls as a function.
- The page's `Inspector` controls. `App::roughness` and `App::radius` are the
  uniforms behind them.
