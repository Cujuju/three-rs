# `webgpu_compute_cloth`

Status: **ported, not graded.** Three.js r188 scores 99468 of 100000 pixels
(99.468%) against its own `examples/screenshots/webgpu_compute_cloth.jpg` here,
over the 0.1% limit. The port scores 99461. The e2e test is `#[ignore]`d with
that reason. The page is on three's own e2e exception list (`test/e2e/puppeteer.js`,
"Timming issues?"): its screenshot shows a white cloth already draped over the
ball, and the harness's clock stands at 0, so the sheet is still flat. Measured
on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. The first frame is 17 draw
calls, most of them the environment's and the background's prefiltering.

A sheet of 31x31 vertices joined by springs, hung from seven of them, with a
ball swinging through it. `Spring Forces` finds each spring's pull and `Vertex
Forces` sums it with gravity, wind and the ball, 360 times a second whatever the
frame rate. The cloth is drawn from the same buffer.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 99468 of 100000 |
| this port vs the same JPEG | 99461 of 100000 |
| this port vs three's graded frame here, 800×500 | 284137 of 400000 differ, none by more than 2 of 255 |
| this port vs three's frame after 240 steps, cloth and wireframe both shown | 267806 of 400000 differ, none by more than 2 of 255 |
| **the 961 vertices after 240 steps** | **0 differ** |

The small differences cover the whole frame, the blurred background included,
and are 1 of 255 in all but about 4500 pixels. The environment is an UltraHDR
JPEG, which the port and Chrome decode with different decoders (`docs/nodes.md`
§8). That is the likely cause; it has not been isolated.

The frame after 240 steps is from `tools/dump-pages/compute_cloth_steps.html`,
the page with 240 steps owed in its first frame.

## What is gated

| what | where |
| --- | --- |
| both kernels, the cloth's, the ball's and the wireframe's stages, against the page's | `tests/nodes_compute_cloth_wgsl.rs` |
| three's 961 vertex positions after 240 steps | `tests/renderer_compute_cloth.rs` |
| gravity, dampening, the ball and the fixed vertices, step by step | the same |
| 360 steps a second, at most a sixtieth of a second in a frame | the same |
| `params.wireframe` and `params.sphere` | the same |
| no build or upload on a steady frame | the steady-frame strip of `tests/e2e/main.rs` |

The two lit fragment stages are compared down to the normal and the view
direction. Below is the image based lighting every standard material shares.

## What the node system gained

`Return()` as a statement and `If()` on a condition that is not a `bool`
(`docs/nodes.md` §104).

## Divergences

- **The GUI is not ported.** What it changes is on `App`, `Params` and `Cloth`.
- **`Vertex Forces` declares its two uniform structs in the other order**, and
  three reads `specularIntensity` through one uniform where the port has two.

Kam's PR #367 ported this page first; the anchors, the free fall and the push of
the ball in `tests/renderer_compute_cloth.rs` are from it.
