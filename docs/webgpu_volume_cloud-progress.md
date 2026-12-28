# `webgpu_volume_cloud`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. Steady frame 11 to 13 ms (debug), 3 draw calls, 973 triangles.

A 128³ `Data3DTexture` (`RedFormat`, `LinearFilter`) of Perlin noise with a
squared falloff from its centre, raymarched by `RaymarchingBox` inside a unit
box drawn `BackSide` and `transparent`. Every step composites under the ones
before it, and the march stops at 95% opacity. A 1×32 canvas gradient on the
inside of a sphere is the sky. The box turns with `performance.now()`, which
is 0 in the graded frame.

## Reconciling with the plans

There is no scout plan. The page follows `examples/webgpu_volume_cloud.html`
at r188, with three's WGSL dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_volume_cloud/` (uncommitted). Three's own frame on this
machine is 0 pixels of 100000 off its reference, so the page is graded. The
example starts from Kam's port in pull request #367, against an earlier pin.

## What was added

Nothing in `src/` but the viewer's entry: `raymarching_box()`, `texture_3d()`,
`ImprovedNoise` and settable uniforms were there from `webgpu_volume_perlin`
and the pages after it.

| area | what |
| --- | --- |
| `examples/` | `webgpu_volume_cloud.rs` |
| `src/bin/` | the viewer entry and its (empty) asset manifest |
| `tests/nodes_texture_wgsl.rs` | `volume_cloud_fragment_matches_three`, the uniforms and the whole colour flow; `cloud_volume_data_matches_three`, the volume's bytes |

## What the WGSL found

The flow matches line for line after `docs/nodes.md` §8's renumbering,
including three things that read like slips in the page and are kept: the two
shading taps are at the ray's own position while the density tap is half a box
over, `mapValue` is reassigned rather than shadowed, and `baseColor` is added
after the march, to an already premultiplied colour.

`range` and `opacity` are separate uniforms from `threshold`, though
`threshold` and `opacity` both start at 0.25.

## What the pixels found

Nothing to chase: the first graded frame passed. The sky's 32 texels are
Chrome's `getImageData()` bytes, not computed ones: interpolating the three
stops at the row centres is one off in some channel of 15 of the 32 rows,
which is below what the grader sees but is not what the page uploads.

## Left out

The `Inspector`'s sliders. `App::parameters` holds the four uniforms they
write.
