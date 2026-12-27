# `webgpu_textures_2d-array`

Status: **ported and graded, 0 of 100000 pixels.** Three.js r188's own frame is
also 0 against `examples/screenshots/webgpu_textures_2d-array.jpg` here.
Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A plane shows one slice of a head scan: 109 `RedFormat` layers of 256 x 256 in
a `DataArrayTexture`, with the layer driven by `oscTriangle( time * 0.5 )`. At
time 0 the layer is 109, one past the last, and the driver clamps it.

## What the page needed

| three | here |
| --- | --- |
| `DataArrayTexture` | `Texture::data_array()`, with the constructor's `NearestFilter`s |
| `generateTextureLoad()` with a `depthSnippet` | `wgsl::texture_load()`'s `layer`; the builder used to refuse an unfilterable array |
| `_copyBufferToTexture()` per layer | `Renderer::write_texture_level()`, which also flips each layer |
| `texture( redArray )` is a `float` | `texture_array()` takes its type from the format |
| `unzipSync()` | `addons::libs::fflate::unzip_sync()` over `flate2`, which `png` already uses |
| `FileLoader` | `loaders::FileLoader`, synchronous |

## What is gated

| what | where |
| --- | --- |
| the material's fragment uniforms and `colorNode` against the page's dump | `tests/nodes_texture_wgsl.rs` |
| each layer uploaded and read, nearest and linear, `flipY` on and off | `tests/renderer_array_texture.rs` |
| stored, deflated, truncated and unknown zip entries | `src/addons/libs/fflate.rs` |
| the page, and no build or upload from the second frame on | `tests/e2e/main.rs` |
