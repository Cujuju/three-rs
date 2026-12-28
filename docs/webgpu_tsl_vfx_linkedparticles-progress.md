# `webgpu_tsl_vfx_linkedparticles`

Status: **ported, not graded.** Three.js r188 scores 25246 of 100000 pixels
(25.246%) against its own
`examples/screenshots/webgpu_tsl_vfx_linkedparticles.jpg` here, over the 0.1%
limit. The port scores the same 25246. The e2e test is `#[ignore]`d with that
reason. The page is on three's own e2e exception list (`test/e2e/puppeteer.js`,
"Black screen"): its screenshot shows a trail of linked particles, and with the
harness's clock at 0 no particle has a link or a colour yet. Measured on an
Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 17 draw calls, most of
them the bloom's, and three dispatches the first time and two after.

A ring of 8192 particles. `Spawn` puts five a frame between where the pointer
was and where it is; `Update` moves the living in a turbulence field, ages them,
and for each finds its two nearest and writes a quad to either in the vertex
buffer the links are drawn from.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 25246 of 100000 |
| this port vs the same JPEG | 25246 of 100000 |
| this port vs three's graded frame here, 800×500 | **0 of 400000 differ** |
| this port vs three's 60th frame, the pointer having moved twice, 800×500 | **0 of 400000 differ** |
| the 300 particles after 60 frames, position, life and velocity | **0 differ** |
| the far ends and the colours of their links | **0 differ** |

The 60 frames are from `tools/dump-pages/linkedparticles_steps.html`, the page's
own text drawn once for each sixtieth of a second.

## What is gated

| what | where |
| --- | --- |
| the three kernels, and both stages of the particles, the links and the background, against the page's | `tests/nodes_linked_particles_wgsl.rs` |
| three's 300 particles and their links after 60 frames | `tests/renderer_linked_particles.rs` |
| the spawn sphere, friction, ageing, the quads, their opacity and what happens to the dead, step by step | the same |
| no build or upload on a steady frame | the steady-frame strip of `tests/e2e/main.rs` |

The background's fragment stage is compared down to the lighting every standard
material shares.

`Update` reads the other particles while the same dispatch moves them, on the
page too, so where a link ends depends on the order the GPU runs them in. Here
both sides agree exactly. The test lets 5% of the ends differ.

The page needed nothing the port did not have.

## Divergences

- **The GUI is not ported.** What it changes is on `App` and `Uniforms`.
- **`instanceMatrix` and `positionNode` are applied in the other order**
  (`docs/nodes.md` §8). The particle mesh's matrices are all the identity.
- `spawnIndex.….toInt()` is a `to_const()`: three names a conversion that is read
  twice, the port on request (`docs/nodes.md` §8).

Kam's PR #367 ported this page first; most of the second case in
`tests/renderer_linked_particles.rs` is from it.
