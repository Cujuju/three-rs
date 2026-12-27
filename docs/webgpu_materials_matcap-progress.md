# `webgpu_materials_matcap`

Status: **ported, not graded.** Three.js r188 itself fails its own reference
for this page on this machine: its frame differs from
`examples/screenshots/webgpu_materials_matcap.jpg` in 131 of 100000 pixels
(0.131%, limit 0.1%). The port scores the same 131. The e2e rung is
`#[ignore]`d for that, and the page stays in the steady-frame ladder. Intel
Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

Against three's own frame, dumped at 800x500 with `tools/dump-webgpu.mjs`, 14127
pixels differ, by at most 5 levels and in 118 pixels by more than 2. All of it is
the JPEG decoder: with `Infinite-Level_02_Tangent_SmoothUV.jpg` decoded by
libjpeg-turbo, which Chromium uses, instead of zune-jpeg, the two frames are
byte-identical.

Lee Perry-Smith's head in a `MeshMatcapNodeMaterial`: an OpenEXR picture of a lit
sphere, read at the normal-mapped view-space normal, is the whole of the shading.
There are no lights. The output is ACES Filmic at exposure 1.

## What was added

| area | what |
| --- | --- |
| `src/loaders/exr_loader.rs` | `ExrLoader`: scanline and tiled single-part files; uncompressed, RLE, ZIPS, ZIP; HALF and FLOAT; RGB(A), Y, Y/RY/BY |
| `src/materials/` | `MaterialKind::Matcap`, `matcap`, `MeshBasicNodeMaterial::matcap()`, `MeshMatcapNodeMaterial` |
| `examples/` | `webgpu_materials_matcap.rs`, and its viewer entry |
| `tests/` | `exr_loader.rs`, bit for bit against `EXRLoader.parse`; `materials_matcap_matches_three`, the fragment stage against three's dump; the rung |

## Not ported

- `EXRLoader`'s PIZ, PXR24, B44 and DWA codecs, deep and multi-part files, and
  its RG and Red output formats. Each is an error that names itself.
- The page's drag and drop and its two GUI parameters.
