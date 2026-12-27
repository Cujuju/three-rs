# `webgpu_centroid_sampling`

Status: **ported, not graded.** Three.js r188 scores 637 of 100000 pixels
(0.637%) against its own `examples/screenshots/webgpu_centroid_sampling.jpg`
here, over the 0.1% limit. The port scores 571. The e2e test is `#[ignore]`d
with that reason. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A hundred squares show the four tiles of a small atlas, without antialiasing on
the left and with it on the right. A selector changes how their uv is
interpolated.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 637 of 100000 |
| this port vs the same JPEG | 571 of 100000 |
| this port vs three's frame here, at 800×500 | 1348 of 400000 differ, all in the captions' line |
| **the same, below the captions** | **0 differ, max channel difference 0** |
| three, and this port, with the JPEG's captions pasted in, vs the JPEG | 59 of 100000 |

The last two hold for the page as it starts, on `normal`. The other four
options were compared with three as well, from copies of the page that start on
each. Below the captions all four differ from three in 0 pixels.

**Why three misses its reference.** The two captions are HTML, which three's
`clean-page.js` does not hide, in the browser's `monospace` font. That font is
not the same here as on the machine that made the JPEG: 578 pixels. The other
59 are on the outlines of the multisampled squares, on the right. The left
canvas matches the JPEG exactly.

**The port's lower score is not a better match.** It draws nothing where the
captions are, which is wrong for fewer pixels than the wrong font is.

## What the page needed

Nothing new: `to_varying_with_interpolation()` was there. The builder now reads
an attribute in the vertex stage where it lies, `varyings.testUV = uv`, instead
of through a copy.

## What is gated

| what | where |
| --- | --- |
| the varying on both sides and the fragment, for all five options, against three's dumps | `tests/nodes_centroid_sampling_wgsl.rs` |
| the pixels of each option, the way back to `normal`, and a resize | `tests/renderer_centroid_sampling.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **One renderer, two render targets.** The page has two renderers, with one
  sample and with four. Here each canvas is a render target, and a quad lays
  them out and applies the output transform. The approach is from Kam's port of
  the page in PR 367.
- **The captions are not drawn.** They are HTML. Their 24px line is left black.
- **The selector is a function**, `set_sampling()`, and the example's second
  argument.
