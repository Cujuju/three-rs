# `webgpu_compute_particles_fluid`

Status: **ported, not graded.** Three.js r188 scores 39897 of 100000 pixels
(39.897%) against its own
`examples/screenshots/webgpu_compute_particles_fluid.jpg` here, over the 0.1%
limit. The reference shows a fluid that has run for a while; the e2e harness
stops the clock at the first frame, and three lists the page in the
`exceptionList` of its `test/e2e/puppeteer.js`. The port scores 39840. The e2e
test is `#[ignore]`d with that reason, as `webgpu_compute_birds`' is. Measured
on an Intel Iris Xe, wgpu on Vulkan.

An MLS-MPM fluid: 32768 particles in a box of 64³ cells. Four kernels a frame
scatter the particles' momentum onto the grid through fixed-point atomics, add
the stress, turn the cells into velocities and gather those back. The mesh reads
the particle buffer in its vertex stage.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 39897 of 100000 |
| this port vs the same JPEG | 39840 of 100000 |
| **this port vs three's frame here**, every channel at 800×500 | **within 2 of 255 everywhere** |
| mean particle position after 10, 20 … 60 steps of 1/60 s, port vs three | equal to 5 decimals |

## What is gated

The graded frame steps by the page's minimum of `1e-5` s, so it shows the
particles where they were filled. The rest is gated here:

| what | where |
| --- | --- |
| the four kernels and the particle's vertex stage, against the page's `m00`-`m03` and `m13` | `tests/nodes_compute_particles_fluid_wgsl.rs` |
| gravity, viscosity, pressure, the pointer, the rounded box and the clamp, one step of 1/60 s worked out by hand | `tests/renderer_compute_particles_fluid.rs` |
| a second of the page's own particles, against three's | the same file |
| no build or upload on a steady frame | the steady-frame strip of `tests/e2e/main.rs` |

The particle's fragment stage is a plain `MeshStandardNodeMaterial` under an
environment. It computes what three's does with the BRDF lookup written inline
where three names it `dfg`, as every standard material's here is.

## What the renderer gained

- Arrays of structs in storage buffers, a bare `return;`, and indexing an
  `array()` held in a variable (`docs/nodes.md` §105).
- `addons::utils::merge_vertices()`.

## Divergences

- **`renderer.compute( [ … ] )` is four calls**, so four compute passes, as the
  other compute pages' are.
- **The GUI is not ported.** `set_particle_count()` is its only control.
