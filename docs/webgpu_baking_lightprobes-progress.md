# `webgpu_baking_lightprobes`

Status: **ported, not graded.** Three.js r188 scores 24025 of 100000 pixels
(24.0%) against its own `examples/screenshots/webgpu_baking_lightprobes.jpg`
here, over the 0.1% limit, and lists the page in `test/e2e/puppeteer.js`'
exceptions. The port scores 23705. The e2e test is `#[ignore]`d with that
reason. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A torus knot in a room whose ceiling is the only thing that glows, lit by the
probes `LightProbeGridVoxelBaker` bakes over the page's first twenty frames.

## Against three's own frames

| comparison | first frame | finished bake |
| --- | --- | --- |
| three.js r188 vs its reference JPEG | 24025 of 100000 | 24042 of 100000 |
| this port vs the same JPEG | 23705 of 100000 | 24042 of 100000 |
| **this port vs three's frame here**, 800×500, any difference | **0 of 400000** | **0 of 400000** |

The first two rows differ on the first frame by the page's progress bar, which
is DOM: with it hidden three scores 23705 too, and that is the frame the last
row is against.

**Why three misses its reference.** The page picks its colors and its knot at
random. The JPEG is a finished bake in other colors, and the suite's frame is
the first, before anything is baked.

Three's finished bake is `tools/dump-webgpu.mjs --html` on
`tools/dump-pages/baking_lightprobes_done.html`, a copy of the page that runs
twenty callbacks before it reports itself rendered.

## What is gated

| what | where |
| --- | --- |
| `LightProbeGridNode` against the page's lit material | `tests/nodes_light_probe_grid_wgsl.rs` |
| the baker's four materials against the page's | `tests/nodes_light_probe_grid_voxel_baker_wgsl.rs` |
| the bake: the voxel, probe and triangle counts, twenty frames to finish, six points of the picture against three's, nothing drawn once done, the last bake kept through a reset | `tests/baking_lightprobes_frames.rs` |
| no build or upload from the fifth frame on (the fourth packs the first pass into the grid, the fifth is the first to trace against it) | the steady-frame strip of `tests/e2e/main.rs` |

## Divergences

- **The DOM is not ported.** The `Reset` button is the example's `reset()`, and
  the progress bar is `LightProbeGridVoxelBaker::progress`.
- The baker's own are in its module docs: when a texture node is rebuilt, how
  an image texture is averaged, and how a `SkyMesh` reaches the bake. None of
  them is on this page.
