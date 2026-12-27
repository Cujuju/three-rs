# `webgpu_backdrop_water`

Status: **graded, passing.** 14 of 100000 pixels against three.js r188's
`examples/screenshots/webgpu_backdrop_water.jpg` (limit 100), Intel Iris Xe,
Mesa 25.3.6, wgpu on Vulkan. Three's own frame, dumped on the same machine
with `tools/dump-webgpu.mjs`, scores the same 14. Of the 400000 full-size
pixels 345 differ from three's frame, each by 1. Steady frame 32 ms (debug
e2e; not measured in release).

Michelle dances on a pillar in water among a hundred pieces of ice. The water
refracts the frame and the depth behind it, and the whole pass is blurred by
its own linear depth, more strongly below the waterline.

The rung also checks the direction of the sky's gradient, that hiding the
water changes the frame, and that the clock and the `floor position` slider
move the ice, the model, the floor and the mixer.

The page and its rung began as Kam's port in pull request 367.

## What was added

* **`addons::voronoi_noise`**, `examples/jsm/tsl/math/voronoiNoise.js`:
  `hash2d`, `voronoi2d`, `hash3d` and `voronoi3d`.
  `tests/nodes_voronoi_wgsl.rs` compares the generated functions with the
  text in three's own water (`m12`) and floor (`m10`) shaders.
* **The page**, `examples/webgpu_backdrop_water.rs`, and a viewer entry.

## Two things the page depends on

* **The sky is deferred in an argument-less `Fn`.** It reads `normalWorld`,
  which the skybox's `BackSide` negates, and the port resolves that node where
  it is made (#352). Built directly, the gradient is upside down. The water
  and the ice refract the sky, so 70418 full-size pixels differed, by up to
  33, while the page still passed at 19.
* **Each piece of ice bobs with its object id as the phase**, as on the page.
  Three's first piece has id 16, measured from the page; `FIRST_ICE_ID` pins
  it.

## What is not ported

- `renderer.inspector` and the `toInspector()` calls, which return their node
  unchanged. The `floor position` slider is `App::floor_position`.
- The water material's `main()` has no WGSL gate of its own. Only its noise
  functions have one; the rest is held by the frame.
