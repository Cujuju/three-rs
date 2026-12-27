# `webgpu_tsl_compute_attractors_particles`

Status: **ported, not graded: three.js fails its own reference here.** 1960 of
100000 pixels against three.js r188's own `test/e2e/image.js`, threshold 0.1%.
Three's own frame on this machine scores the same 1960, and at the full 800x500
the port's frame differs from it in 2 pixels of 400000 (max channel difference
32). The rung is `#[ignore]`d for that reason. Intel Iris Xe, Mesa, wgpu on
Vulkan.

262144 sprites in two `instancedArray`s. An init kernel hashes a position in a
flat slab and a small velocity for each; an update kernel attracts every
particle to three points, spins it about each one's axis, limits and damps its
speed and wraps it in a box.

## What was added

Three's WGSL was dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_tsl_compute_attractors_particles/` (uncommitted). `m00` and
`m01` are the two kernels, `m04` and `m05` the sprite; those four are the
fixtures.

| area | what |
| --- | --- |
| `src/nodes/tsl.rs` | `uniform_array_vec3_settable()`: a `uniformArray( [ Vector3 ] )` the application writes between draws |
| `examples/` | `webgpu_tsl_compute_attractors_particles.rs` |
| `src/bin/` | the viewer entry and its (empty) asset manifest |
| `tests/nodes_compute_particles_wgsl.rs` | both kernels whole, and the sprite's fragment flow, against three's text |

## What the pixels found

The first frame differed in 70311 pixels. `uint( Math.random() * 0xffffff )`
prints through `Math.trunc()`; the example rounded, which moved one of the six
seeds by one and with it every particle's velocity.

Grade three's frame from the dump's `actual_full.png`. Its `actual.jpg` is a
preview, and scores 2284 where the frame scores 1960.

three writes `particleMassMultiplier` to a function-local var and copies that
into the shared one before the kernel reads it. The port assigns the shared var
directly; the WGSL test folds the copy.

## What is not ported

- The inspector's GUI. Its uniforms are fields of `Particles`, and `reset()`,
  `set_controls_mode()` and `set_helper_visible()` are its functions.
- The pointer. `Attractor::on_events()` is the page's `change` and
  `dragging-changed` listeners; the viewer hands the transform controls no
  pointer, so it runs only for a caller that does. A test moves an attractor and checks
  what the listener writes.
