# `webgpu_vxgi`

Status: **graded, passing.** 0 of 100000 pixels against three.js r188's
`examples/screenshots/webgpu_vxgi.jpg` (limit 100), Intel Iris Xe, Mesa
25.3.6, wgpu on Vulkan. Three's own frame, dumped on the same machine with
`tools/dump-webgpu.mjs`, is also 0 from that reference, and at the full 800x500
the port's frame is 0 of 400000 pixels from three's. Steady frame 40 ms in the
debug rung, on a machine that was also compiling; 25 draw calls and 655
triangles on the first frame, and 14 compute dispatches, which later frames do
not repeat.

A Cornell box with one shadow-casting point light. A pre-pass draws view normals
and velocity. `vxgi()` voxelizes the scene into a 128-cell grid, lights it
through the point light's shadow cube, bounces the light once and builds the
mips. Then it gathers three cones per pixel into an AO and an irradiance
texture. The scene pass takes the irradiance through
`builtinIndirectDiffuseContext()`, and `traa()` resolves the frame.

## What was added

| area | what |
| --- | --- |
| `src/addons/vxgi/` | `VXGISceneCollector.js`, `VXGIVolume.js`, `VXGIConeTracer.js` and `VXGINode.js` |
| `src/renderer/` | the indirect diffuse context of a pass; storage textures bound at a mip; uniform arrays in kernels |
| `src/nodes/` | `texture_3d_load_level`, read-only storage arrays, shadow maps read as depth |
| `examples/` | `webgpu_vxgi.rs`; a viewer entry, last in the list |
| `tests/` | the `webgpu_vxgi` rung and its row in `steady_frame_builds_nothing`; `nodes_vxgi_wgsl.rs`; `vxgi_frames.rs`; `storage_mips_frames.rs` |

`docs/nodes.md` §100 is the long form.

## What is checked, and how

- All fourteen dispatches, by name, order and whole WGSL text, against three's
  dump of the page (`tests/fixtures/webgpu_vxgi/`).
- The cone gather's text, from the tangent frame on. The G-buffer decode ahead
  of it spills its temporaries differently, and only the rung covers it.
- The settings the page leaves alone, on the GPU in `vxgi_frames.rs`: zero to
  three bounces, directional radiance, the voxel views, and directional and
  spot lights. Three was not dumped with these settings. The test compares each
  with another path that should agree with it, such as a light's shadow map with
  a traced shadow cone. **Directional radiance is checked no other way.**

## Not ported

The page's GUI. Its settings are public fields and setters of `VxgiNode` and
`VxgiVolume`, and `update_postprocessing()` in the example is what its lists
call. `docs/nodes.md` §100.3 lists where the library differs from three.
