# `webgpu_backdrop_area`

Status: **graded, passing.** 3 of 100000 pixels against three.js r188's
`examples/screenshots/webgpu_backdrop_area.jpg` (limit 100), Intel Iris Xe,
Mesa 25.3.6, wgpu on Vulkan. Three's own frame, dumped on the same machine
with `tools/dump-webgpu.mjs`, scores the same 3, and the port's frame is
pixel-identical to it (max channel difference 0). Steady frame 13 ms (debug
e2e; not measured in release).

Michelle stands inside a transparent double-sided box that filters the frame
behind it. The page has four materials for the box and starts on `checker`:
`hashBlur( viewportSharedTexture(), .05 )`, kept to a checkerboard by
`backdropAlphaNode` and `opacityNode`, with squares sized by `modelScale`.
The background is a `hue()` of a gradient.

The other three materials (`blurred`, `depth`, `pixel`) are the page's
inspector option and the example's `set_effect`. Each was compared with
three's frame of the page edited to start on it (`dump-webgpu.mjs --html`),
and each is pixel-identical too. The rung draws all four, checks that no two
are the same, and checks that `box scale x` moves the frame and moves it back.

The page and its rung began as Kam's port in pull request 367.

## What was added

* **`hash_blur_with` is an `Fn` again.** `hashBlur` is an `Fn` in three, so
  its body runs once per build. A transparent `DoubleSide` material is built
  once for its back faces and once for its front faces, and `sample()` clones
  the viewport node in each build. `ViewportSharedTextureNode
  .updateReference()` returns the node itself, so the front faces' clones pass
  the once-a-render guard and copy the frame again, now with the back faces in
  it. The port built its taps once, so both sides shared one copy. The page
  passed at 4 pixels either way, but 30091 of the 400000 full-size pixels
  differed from three's frame, by up to 29. `tests/renderer_viewport_shared.rs`
  is the gate. `tap` now has to be `'static`.
* **The page**, `examples/webgpu_backdrop_area.rs`, and a viewer entry.

The blur loop's WGSL was already gated against this page's `m08` by
`tests/nodes_display_wgsl.rs`' `hash_blur_loop_matches_three`.

## What is not ported

- `renderer.inspector`. Its two `box scale` sliders are `volume`'s `scale`.
