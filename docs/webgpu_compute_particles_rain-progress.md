# `webgpu_compute_particles_rain`

Status: **graded.** 6 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame on this machine scores
the same 6, and the port's frame is pixel-identical to it at the full 800x500
(0 differing pixels, max channel difference 0). Intel Iris Xe, Mesa 25.3.6,
wgpu on Vulkan.

50000 drops fall on a box and Suzanne. An orthographic camera above the scene
draws layer 1 with `scene.overrideMaterial` writing `positionWorld` into a
1024x1024 half-float target; the update kernel reads the texel under each drop,
leaves a ripple where it lands and starts it again at the top.

## Reconciling with the plans

There is no scout plan. The page was first ported by Kam in pull request 367,
against the r187 pin and without a merge; this is that port on r188. Two
things in it differ from three's r188 dump and were put right: the random
generator starts at the page's first draw, and the respawn hash adds the
instance index to `time` as floats before the cast to a seed, where the pull
request cast `time` first. Three's WGSL is in
`tests/fixtures/webgpu_compute_particles_rain/`, verbatim from
`tools/dump-webgpu.mjs`.

## What was added

| area | what |
| --- | --- |
| `src/renderer/mod.rs` | a kernel's `deltaTime` is the frame's; it was always 0 |
| `examples/` | `webgpu_compute_particles_rain.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/renderer_compute_points.rs` | `time` and `deltaTime` read back from a kernel over three renders |
| `tests/nodes_compute_particles_wgsl.rs` | both kernels whole, and the flows of the drop, ripple and collision materials, against three's text |

## What the pixels found

Nothing. `deltaTime` is 0 in the graded frame, so the missing uniform would
not have shown: with it at 0 the ripples never age.

The collision material's fragment has one line three's does not,
`DiffuseColor.w = 1.0`. `Renderer.renderObject()` sets the override's
`transparent` to a chain of `||` that ends in `null` for an opaque source, and
`isOpaque()` asks for `=== false`. The opacity is 1 either way.

## What is not ported

- The inspector's GUI. Its three controls are `App::collision_box_pos_ui`, the
  box's own scale and `set_drop_count()`.
- `BufferGeometryUtils.mergeGeometries()` is not in the crate. The example
  merges its three planes itself.
- `scene.name`, which only labels the passes.
