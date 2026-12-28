# `webgpu_compute_particles`

Status: **ported, not graded: three.js fails its own reference here.** 536 of
100000 pixels against three.js r188's own `test/e2e/image.js`, threshold 0.1%.
Three's own frame on this machine scores the same 536, and the port's frame is
pixel-identical to it at the full 800x500 (0 differing pixels, max channel
difference 0). The rung is `#[ignore]`d for that reason. Intel Iris Xe, Mesa
25.3.6, wgpu on Vulkan.

200000 sprites in three `instancedArray`s. An init kernel lays them out in a
447-wide square and hashes a colour for each; an update kernel applies gravity,
bounce and friction every frame; a hit kernel pushes the ones within 3 units of
the pointer.

## Reconciling with the plans

There is no scout plan. The page was first ported by Kam in pull request 367,
against the r187 pin and without a merge; this is that port on r188, with the
buffers, kernels and material split out of `init()` so a test can build them.
Three's WGSL was dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_compute_particles/` (uncommitted). `m00` and `m01` are the
two kernels, `m04` and `m05` the sprite.

## What was added

Nothing in `src/` but the viewer's entry.

| area | what |
| --- | --- |
| `examples/` | `webgpu_compute_particles.rs` |
| `src/bin/` | the viewer entry and its (empty) asset manifest |
| `tests/nodes_compute_particles_wgsl.rs` | both kernels whole, and the sprite's fragment flow, against three's text |

## What the pixels found

Nothing to chase. The graded frame is the first update after the init kernel:
every particle starts at y = 0, takes one step of gravity and is put back on
the floor.

`instanceIndex.mod( amount )` is by the fractional `Math.sqrt( 200000 )`, but
the constant takes the type of its uint operand, so three emits `447u`. The
offset is a float node and keeps its fraction.

## What is not ported

- The inspector's GUI. Its four uniforms are fields of `App::particles`.
- The pointer listener. `pointer_move()` is the page's `onMove()`; the viewer
  does not call it, so the hit kernel runs only for a caller that does. No test
  dispatches it.
- `controls.touches`: the port's `OrbitControls` takes no touch mapping.
