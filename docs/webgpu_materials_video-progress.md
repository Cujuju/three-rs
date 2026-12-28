# `webgpu_materials_video`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. Steady frame 63 to 145 ms (debug), 201 draw calls, 2401 triangles.

`sintel.mp4` cut into 20 x 10 cubes. Every cube is a `MeshPhongMaterial` of its
own hue, all sharing one `VideoTexture`, under one directional light. After 200
frames the cubes start to drift; every 1000 they turn back.

## Reconciling with the plans

There is no scout plan. The rung follows
`examples/webgpu_materials_video.html` at r188, and three's WGSL was dumped by
`tools/dump-webgpu.mjs` into `target/dumps/webgpu_materials_video/`
(uncommitted). Three's own frame on this machine is 0 pixels off its reference,
so the page is graded. The port's frame and three's are the same by three's
comparison at the full 800 x 500 too: 0 of 400000.

The page seeks to 3 s when the video starts to play, and
`test/e2e/deterministic-injection.js` stops the clock, so the graded frame shows
the video's frame 72.

## What was added

| area | what |
| --- | --- |
| `src/media/` | an MP4 reader, an H.264 Constrained Baseline decoder, `Video`, `VideoFrame` and `VideoDecoder` |
| `src/textures/video_texture.rs` | `VideoTexture`, `VideoFrameTexture` |
| `src/renderer/mod.rs` | an uploaded texture whose image changes size gets a new GPU texture |
| `tools/video_reference.mjs` | writes ffmpeg's checksum of every frame, and Chrome's texels of the frame at 3 s |
| `tests/video_decode.rs` | the decoder against both |
| `tests/nodes_display_wgsl.rs` | `a_mapped_phong_material_matches_three`, over three's cube |

No crate in `Cargo.lock` decodes H.264, so the decoder is in the tree. It covers
what this file uses and refuses everything else by name: other profiles (B
slices, CABAC, 8x8 transforms, interlacing), several slices or reference frames,
and weighted prediction. All 1252 frames match ffmpeg's bit for bit.

Colours follow Chrome's conversion: BT.601 limited range, chroma interpolated
between sample centres. 105 of the graded frame's 391680 channels are one off
from the texels Chrome uploads; the rest are equal.

## What the pixels found

Nothing to chase: the first graded frame passed. Under the pinned clock the
video never moves, so the rung then moves the clock on by 1 s and checks that
the texture takes the frame at 4 s with exactly one upload.

## What is not ported

- The browser calls `requestVideoFrameCallback()`; the port has no event loop,
  so the page calls `VideoTexture::update()` once per frame. A frame the texture
  already has is not uploaded again.
- `Video` is silent and seeks at once, so `readyState`, `seeking` and the
  element's events have nothing to stand for.
