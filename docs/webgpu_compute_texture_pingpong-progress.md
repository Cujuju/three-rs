# `webgpu_compute_texture_pingpong`

Status: **ported, not graded.** Three.js r188 scores 11207 of 100000 pixels
(11.2%) against its own
`examples/screenshots/webgpu_compute_texture_pingpong.jpg` here, over the 0.1%
limit. The port scores the same 11207. The e2e test is `#[ignore]`d with that
reason. The page is not in `test/e2e/puppeteer.js`' exceptions. Measured on an
Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A kernel fills a 512² half-float `StorageTexture` with noise once a second,
and another blurs one texture into the other every frame, in alternating
directions. The plane shows the one just written.

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 11207 of 100000 |
| this port vs the same JPEG | 11207 of 100000 |
| **this port vs three's frame here**, raw, at 800×500 | **0 of 400000** |

**Why three misses its reference.** The noise is
`fract( sin( dot( n, vec2( 12.9898, 4.1414 ) ) ) * 43758.5453 )`. The
multiplication brings the last bits of `sin()` into the picture, and WGSL
leaves those to the implementation, so each GPU draws its own noise. The seed
is not the reason: `Math.random()` is the harness's deterministic one on both
sides.

## What is gated

| what | where |
| --- | --- |
| both kernels, whole modules, against r188's dump, and which texture each direction reads and writes | `tests/nodes_texture_wgsl.rs` |
| over five frames, by readback: the five-tap blur of the texels actually read, the texture shown, a frame starting from the last one's output, and a reseed only on `ping`'s turn | `tests/compute_texture_pingpong_frames.rs` |
| no build or upload from the third frame on (the second is the first to run the other direction and to sample `ping`) | the steady-frame strip of `tests/e2e/main.rs` |

The five-frame test is the one contributed in #367, moved to a file of its own.
