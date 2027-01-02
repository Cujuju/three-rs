# `webgpu_hdr`

Status: **ported, not graded on this machine.** three.js r188 itself scores
3593 of 100000 pixels (3.6%) against its own
`examples/screenshots/webgpu_hdr.jpg` here, so the e2e test is `#[ignore]`d.
The canvas is not where it fails. The page draws only values above 1, which a
standard-range screenshot shows as white, and the text in the reference is the
page's `#no-hdr` notice ("The browser says your device or monitor doesn't
support HDR…"), a DOM element laid out in the machine's own font. The port has
no DOM and its white frame scores 11200, the notice's box.

What the page does draw is graded against three's canvas instead:
`tools/hdr_canvas_reference.mjs` copies the page's `rgba16float` canvas after
each of four frames, moving the brush with the page's own `onPointerMove()`,
and `tests/hdr_canvas_frames.rs` compares every tenth texel of every tenth
row. On Intel Iris Xe (Mesa 25.3.6, wgpu on Vulkan) all 32000 values are equal
to the bit, up to 2.73.

## What was added

| area | what |
| --- | --- |
| `src/renderer/` | `RendererParameters::output_type`, `parameters.outputType`: `None` / `UnsignedByte` is the 8-bit canvas, `HalfFloat` an `rgba16float` one, anything else `Error::UnsupportedTextureType`. `read_canvas_pixels()` clamps a half-float canvas to 8 bits; `read_canvas_pixels_rgba16f()` returns its values |
| `src/math/` | `ColorSpace::ExtendedSrgb`, `ExtendedSRGBColorSpace` of `addons/math/ColorSpaces.js`, which converts as sRGB does |
| `examples/` | `webgpu_hdr.rs` |
| `tests/` | the canvas test above, the brush's WGSL against the dump (`nodes_display_wgsl`), the ignored grade and the steady-frame entry |

## What is missing

The extended range reaches a surface that takes
`wgpu::SurfaceColorSpace::ExtendedSrgb`, which is `toneMapping: { mode:
'extended' }` in a browser; `Renderer::surface_output()` asks for it. Where a
native surface has none, the viewer shows this page as an SDR display does:
white, until the intensity is lowered.
