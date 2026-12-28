# `webgpu_rendertarget_2d-array_3d`

Status: **ported, not graded.** Three.js r188 scores 739 of 100000 pixels
(0.739%) against its own
`examples/screenshots/webgpu_rendertarget_2d-array_3d.jpg` here, over the 0.1%
limit, and lists the page in `test/e2e/puppeteer.js`' exceptions. The port
scores 1629. The e2e test is `#[ignore]`d with that reason. Measured on an
Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A CT scan of a head, 109 slices, is shown four times as a stack of translucent
quads: from a `DataArrayTexture`, a `Data3DTexture`, a `RenderTarget` with 109
layers and a `RenderTarget3D`. A quad copies one slice into both targets every
50 ms.

## Against three's own frame

| comparison, targets holding 53 slices | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 739 of 100000 |
| this port vs the same JPEG | 1629 of 100000 |
| this port vs three's frame here, at 800×500 | 8615 of 400000 differ, all inside the captions' boxes |
| **the same, outside the captions** | **0 differ, max channel difference 0** |
| this port with three's captions pasted in, vs the JPEG | 739 of 100000 |

**Why three misses its reference.** The four captions (`.viewport-label`) are
HTML over the canvas, which three's `clean-page.js` does not hide, in the
browser's `monospace` font. That font is not the same here as on the machine
that made the JPEG. All 739 pixels are in the captions.

**Why 53 slices.** The harness pins `Date` and `performance.now()` but not
`setInterval()`, so three's screenshot is taken after some number of slices.
Three's frame here holds 53, and so does the reference: 52 or 54 score worse.
The port's clock is pinned, so its first frame would hold one slice. The rung
fires the interval 52 more times before the frame.
`webgpu_rendertarget_2d-array_3d out.png 53` writes the same image.

## What the page needed

- `RenderTarget::set_depth()` and `RenderTarget::new_3d()`, and
  `Renderer::set_render_target_layer( target, activeCubeFace )`
- `addons::texture_helper::TextureHelper`, from
  `examples/jsm/helpers/TextureHelperGPU.js`
- `texture_layer()`, three's `texture( map ).depth( layer )` at the default uv,
  and `texture_3d_sample()`, typed by the volume's format
- one node per attribute name, as `AttributeNode.getHash()` gives three's
  builder, so two reads of `uvw` share a varying

## What is gated

| what | where |
| --- | --- |
| the four helpers' fragments, one vertex shader, both quads and the background against the page's dump | `tests/nodes_render_target_layers_wgsl.rs` |
| drawing, clearing and resizing one layer or slice, read back and sampled | `tests/renderer_render_target_layers.rs` |
| `TextureHelper`'s geometry | `src/addons/texture_helper.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **The captions are not drawn.** They are HTML.
- **One camera and one `OrbitControls`.** The page has four of each, with equal
  settings on the same canvas, so they never differ.
- **Layered targets hold colour only**: see `docs/nodes.md` §8.
