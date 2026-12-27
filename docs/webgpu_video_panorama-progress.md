# `webgpu_video_panorama`

Status: **green.** 9 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%; three's own frame on this machine is 8 off.
Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. Steady frame 3 ms (debug).

`pano.webm` on the inside of a sphere, with the camera half a unit from the
middle. A drag turns the view; the latitude stops at 85 degrees.

## Reconciling with the plans

There is no scout plan. The rung follows
`examples/webgpu_video_panorama.html` at r188, and three's WGSL was dumped by
`tools/dump-webgpu.mjs` into `target/dumps/webgpu_video_panorama/`
(uncommitted). Both stages of its material are the same, byte for byte, as
`webgpu_video_frame`'s plane, which `a_mapped_basic_material_matches_three` in
`tests/nodes_display_wgsl.rs` already covers.

At the full 800 x 500 the port's frame and three's are never more than 2 of 255
apart.

The page names `pano.webm` first and `pano.mp4` second. Chrome plays the first,
so the port does.

## What was added

| area | what |
| --- | --- |
| `src/media/webm.rs` | a WebM reader: one VP8 track, with its key frames and hidden frames |
| `src/media/vp8.rs`, `vp8_tables.rs` | a VP8 decoder, RFC 6386, all four versions of the bitstream |
| `src/media/video.rs` | `Video` over either format; BT.709 at 720 lines and up; display size where pixels are not square |
| `tools/video_reference.mjs` | ffmpeg's checksums of `pano.webm` and of a small file for each version, and Chrome's texels |
| `tests/video_decode.rs` | the decoder against them, and against damaged files |
| `src/bin/viewer_app.rs`, `web/src/shell.rs` | the page's pointer listeners |

All 189 frames match ffmpeg's bit for bit. In the rows of the first frame that
the fixture keeps, 21822 of 552960 channels are one off from the texels Chrome
uploads and the rest are equal.

## What the pixels found

Nothing to chase in the renderer: the first graded frame passed. Under the
pinned clock neither the video nor the camera moves, so the rung then drags the
view past the limit, moves the clock on by 1 s, and checks the camera's angles
and that the new frame is uploaded exactly once.

## What is not ported

- `pano.mp4` is H.264 Main profile, which the H.264 decoder refuses.
- VP8 with an alpha channel, VP9, AV1, lacing, encryption and sound in WebM are
  refused or skipped. The container's colour elements are not read.
- A release build decodes and converts a 1080p frame in 50 to 70 ms on a busy
  laptop, more than the 40 ms the video gives it, so live playback drops frames.
- `Video` is silent and seeks at once; see `webgpu_materials_video`.
