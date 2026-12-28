# `webgpu_video_frame`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. While the video plays, 34 to 58 ms a frame over two runs (debug, one
decode and upload included), 2 draw calls, 3 triangles.

`MP4Demuxer` splits `sintel.mp4` into chunks, a `VideoDecoder` turns them into
`VideoFrame`s, and a `VideoFrameTexture` shows each on a plane. After the last
frame the page removes the plane.

**The graded frame is black.** Three's harness waits for the network to go idle
before the page's one animation frame, and by then the video is over. Passing it
shows only that the plane is gone, so the rung does more; see below.

## Reconciling with the plans

There is no scout plan. The rung follows `examples/webgpu_video_frame.html` at
r188. Three's own frame on this machine is 0 pixels off its reference, so the
page is graded.

## What was added

`src/media/` and `src/textures/video_texture.rs` came with
`webgpu_materials_video`; see [its notes](webgpu_materials_video-progress.md).
What this page alone uses:

| area | what |
| --- | --- |
| `src/addons/demuxer_mp4.rs` | `MP4Demuxer` |
| `src/media/video.rs` | `VideoDecoder`, `EncodedVideoChunk`, `VideoDecoderConfig` |
| `src/textures/video_texture.rs` | `VideoFrameTexture` |
| `src/renderer/mod.rs` | a texture whose image changes size, from no image to the first frame |
| `tools/dump-pages/video_frame_held.html` | the page stopped on frame 720, for three's render of it |
| `tests/nodes_display_wgsl.rs` | `a_mapped_basic_material_matches_three`, over the plane of that page |

## What the pixels found

Nothing to chase. Before the graded frame the rung:
- renders once with no frame decoded, so the first frame has to replace a
  one-texel texture under a live material;
- decodes to frame 720 and compares it with three's own render of that frame,
  `tests/fixtures/video/webgpu_video_frame_held.jpg`: 0 of 100000 pixels, and 0
  of 400000 at full size against the uncommitted PNG;
- times three more frames as the video plays on.

The rung takes 20 s in a debug build, nearly all of it decoding 1252 frames.

## What is not ported

- The browser decodes on its own thread, any number of frames between two
  animation frames. The port decodes one per rendered frame.
- `VideoFrame.close()`: dropping the frame frees it.
- The page's status log.
