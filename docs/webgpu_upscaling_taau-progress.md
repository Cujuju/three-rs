# `webgpu_upscaling_taau`

Status: **ported, not graded on this machine.** Three.js r188 scores 612 of
100000 pixels (0.6%) against its own
`examples/screenshots/webgpu_upscaling_taau.jpg` here, over the 0.1% limit.
The port scores 611 against the same JPEG. Measured on an Intel Iris Xe, wgpu
on Vulkan. The e2e test is `#[ignore]`d with that reason, as
`webgpu_postprocessing_retro`'s is.

The page is in the steady-frame strip, held to zero from its fourth frame.
Frame one resolves against TAAU's 1×1 previous depth, which is then resized to
the pass's depth, as three does, and the history and the resolve swap every
frame. Frame two makes three texture views and two bind groups for the other
half of the swap and the resized depth. Frame three makes one bind group, for
frame one's history with the resized depth. Frame four creates nothing.
A steady frame is 81 draw calls and 142372 triangles; frame one has one more
of each, the history seed.

The page draws the animated Littlest Tokyo model, lit by a dim
`RoomEnvironment`, at half the canvas into an `output` + `velocity` MRT.
`taau()` upsamples it to the full canvas, and an RCAS `sharpen` at 0.2
sharpens the result.

## Grade first

The e2e harness grades at 400×250. The last row compares the two frames at
full size.

| comparison | differing pixels |
| --- | --- |
| three.js r188 vs its own reference JPEG | 612 of 100000 |
| this port vs the same JPEG | 611 of 100000 |
| this port vs three's frame on this machine, 800×500, > 2 of 255 | 252 of 400000 (max 14) |

Against the reference, the diff is along the model's thin wires, poles and
railings, which are drawn at 400×250 before upsampling. The reference was
captured on another GPU, which rasterises them differently.

## What is graded: the first frame

Three registers TAAU's pipeline callbacks while the first
`renderPipeline.render()` builds the output, after that frame's before
callbacks have run. So the graded frame is unjittered: the jitter uniform is
still `( 0, 0 )` and only the after callback runs. The history is the
`TAAU.seed` bilinear upscale of the beauty, and the previous depth is a 1×1
texture that reads zero.

The previous camera matrices are the camera's at construction. `OrbitControls`
has called `camera.lookAt()` by then, and `lookAt()` updates the world matrix
first, so they already hold the camera's position. A depth of zero is then a
point on its near plane, nearer than anything drawn: every pixel off an edge
is disoccluded and takes the full 9-tap reconstruction, and only the edges
keep the seed. This depends on `PerspectiveCamera::look_at()` updating the
world matrix as three's does. While it did not, the port cloned the identity,
kept the seed nearly everywhere, and scored 2989.

`TaauNode::attach` installs its hooks up front and skips the first before
call, so the port renders the same frame.

The mixer is updated with `timer.getDelta()`, 0 on the graded frame, so the
model is posed at the clip's first keyframe.

## What is checked

- **The two TAAU quads**, against three's dump of the page, in
  `tests/nodes_display_wgsl.rs`:
  - `taau_seed_matches_three` (`m35`).
  - `taau_resolve_matches_three` (`m36`, the whole `main()`), with
    `taau_clip_aabb_matches_three` and `taau_flicker_reduction_matches_three`
    on its two layout functions.

  The page's RCAS quad (`m37`) is the shader of the `sharpen_m03_rcas`
  fixture, so it is not gated twice.
- **The node over frames**, on the GPU, in `tests/taau_frames.rs`. A white
  box at half of a 48×48 canvas:
  - The output is 48×48 while the pass is 24×24.
  - The first frame matches a plain bilinear resolve of the same pass,
    except within 3 px of the silhouette, and by no more than 25 there.
  - 47 more frames of a static scene converge (the last step moves no
    pixel by more than 12). The inside stays white, the background black,
    and the blended pixels sit on the silhouette.
  - When the box moves for three frames, the region it vacated holds no
    ghost.

  `tools/dump-pages/taau_frames.html` draws the same frames with three's own
  node: 63 pixels off the plain resolve by at most 15, and a last step of at
  most 11, 241 in total. The port measures the same three numbers.

## Differences from the page

- **`sharpen( taauNode.getTextureNode(), params.sharpness )`** is
  `SharpenNode::new( &taau.texture(), float( 0.2 ), false )`. Three passes a
  number, which is a constant in its shader, so the GUI's
  `sharpenNode.sharpness.value = …` has no effect. `sharpen()` would also put
  an `RTTNode` around a texture node that three's `convertToTexture()`
  passes through.
- **One scene.** Three replaces `scene` after `renderer.init()`, and the
  model's load callback adds it to the replacement, the one with the
  background and environment. The port builds only that scene.
- **No GUI.** The bilinear/TAAU switch, the resolution-scale slider and
  the sharpening controls are not ported. The page's initial state is.
