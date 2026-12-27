# `webgpu_loader_texture_ktx2`

Status: **ported, not graded on this machine.** three.js r188 itself scores
2078 of 100000 pixels (2.1%) against its own
`examples/screenshots/webgpu_loader_texture_ktx2.jpg` here, so the e2e test is
`#[ignore]`d. The canvas is not where it fails: the page is a document, and
its headings, descriptions and labels are laid out in the machine's own fonts.
The port has no DOM, draws none of them, and scores 3676.

What the page draws is graded against three's canvas instead.
`tools/loader_texture_ktx2_reference.mjs` scrolls the page to six places,
runs its own `animate()` at each and saves the canvas; between them the six
show every file. `tests/loader_texture_ktx2_frames.rs` scrolls the port to the
same places. On Intel Iris Xe (Mesa 25.3.6, wgpu on Vulkan) all sixteen
textures load and all six 800 by 500 canvases are equal to the byte: rgba8,
rgba16, rgba32, rgb9e5, r11g11b10, ASTC 4x4, ETC1, ETC2, BC1, BC3, BC4, BC5,
BC7, and ETC1S and UASTC transcoded.

## What was added

| area | what |
| --- | --- |
| `src/` | nothing: `Ktx2Loader` and the renderer already did all of it |
| `examples/` | `webgpu_loader_texture_ktx2.rs`, with the document's layout as numbers and `scroll_y` for `window.scrollY` |
| `src/bin/` | the viewer's wheel scrolls this page |
| `tests/` | the canvas test above, the ignored grade and the steady-frame entry. The page's one material is the one `a_mapped_basic_material_matches_three` compares; the two dumps are the same file |

## What differs from the page

- The text and the card shadows are not drawn.
- The sections' positions are Chrome's at a window 800 pixels wide. At another
  width the columns re-flow as the page's do, but a description that wraps
  onto one more line does not push the sections below it down.
- `animate()` sets the full viewport before its `clear()`. The page does not,
  and its clear misses most of the canvas from the second frame on, which
  shows only as the page's white background because a browser empties the
  canvas between frames. The port's canvas keeps the last frame.
- Kam's port of the same page (#367) worked out the re-flow rule first.
