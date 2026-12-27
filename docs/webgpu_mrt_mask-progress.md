# `webgpu_mrt_mask`

Status: **graded, passes.** 8 of 100000 pixels differ from
`examples/screenshots/webgpu_mrt_mask.jpg`, the same 8 as three.js r188's own
frame here: all 400000 pixels of the 800x500 frame equal three's on Intel Iris
Xe (Mesa 25.3.6, wgpu on Vulkan).

A scene pass with two attachments, `output` and `mask`. Michelle and the blue
sphere write the mask through their own `material.mrtNode`; the blurred mask
is added to the picture, so only those two glow.

## What was added

| area | what |
| --- | --- |
| `src/materials/` | `render_output_to()`, `RenderOutputNode` with its colour space given. `output.renderOutput()` in the MRT of a pass is built in the working colour space without tone mapping, where it only clamps the alpha |
| `examples/` | `webgpu_mrt_mask.rs` |
| `tests/` | the page's WGSL against the dump (`mrt_mask_matches_three`): the MRT members of a sphere, the masked sphere and Michelle, the blur, and the output; the rung and the steady-frame entry |

Everything else was there: per-material `mrtNode` (`docs/nodes.md` §23), the
sigma 20 `gaussianBlur()` with merged taps, and Michelle's animation.

## What differs

`renderOutput()` in three reads the tone mapping and the colour space from the
builder it is built in. The port's nodes are built before that is known, so the
page names them. `animate()` draws the blur before the pipeline, as every page
with a `GaussianBlurNode` does.
