# `webgpu_morphtargets_face`

Status: **green.** 1 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. Steady frame 4 to 9 ms over two runs (debug), 5 draw calls, 8043 triangles.

`facecap.glb`: a head with 52 blend shapes, two eyes and teeth, recorded with
Face Cap and packed by `gltfpack`:
- geometry and animation: `EXT_meshopt_compression` bufferViews over
  `KHR_mesh_quantization` accessors;
- one `KHR_texture_basisu` KTX 2.0 map behind a `KHR_texture_transform`,
  shared by all four meshes;
- morph targets of positions and normals, relative to the base mesh, whose 52
  influences are one track.

A `RoomEnvironment` PMREM is the only light. The background is a flat
`0x666666`, and the output uses `ACESFilmicToneMapping`.

## Reconciling with the plans

There is no scout plan. Three excepted this page from its own e2e at the
previous pin and grades it again at r188. The rung follows
`examples/webgpu_morphtargets_face.html` at r188, and three's WGSL was dumped
by `tools/dump-webgpu.mjs` into `target/dumps/webgpu_morphtargets_face/`
(uncommitted). Three's own frame on this machine is also 1 pixel of 100000 off
its reference, so the page is graded, not ignored. The port's frame and
three's differ in 0 pixels by the same comparison.

## What was added

Nothing in `src/` but the viewer's entry: the loaders, `getEntry()`'s normal
targets, `scene_resolver_for()` and the morph track were already there.

| area | what |
| --- | --- |
| `examples/` | `webgpu_morphtargets_face.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_display_wgsl.rs` | `morph_normals_match_three`, over three's `m15`, the head's vertex stage |

`tests/gltf_meshopt.rs` already held the asset's bytes and the head's weights
at six sample times to three's.

## What the pixels found

Nothing to chase: the first graded frame passed. The frame does exercise the
morph loop: the clip's first key has 39 of the 52 influences non-zero.

The page renders before it calls `controls.update()`, and it moves
`controls.target` after the constructor's own `update()`. The graded frame
therefore looks at the origin and every later one at `( 0, 0.15, -0.2 )`. The
port keeps that order.

## What is not ported

- `renderer.inspector` and its 52 sliders draw nothing into the canvas.
- Three binds the quantized attributes as they are (`uint16x4` positions,
  `snorm8x4` normals, `uint32x2` uvs) and converts them in the shader. The
  port's loader widens them to `f32` on the CPU, as in
  `webgpu_loader_gltf_compressed`.
