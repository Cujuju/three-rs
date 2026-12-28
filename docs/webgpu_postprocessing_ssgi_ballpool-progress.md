# `webgpu_postprocessing_ssgi_ballpool`

Status: **rendering ported; the physics is a stand-in; not graded.** three.js
r188 scores 72684 of 100000 pixels (72.7%) against its own
`examples/screenshots/webgpu_postprocessing_ssgi_ballpool.jpg` here, over the
0.1% limit, and lists the page in `test/e2e/puppeteer.js`' exceptions. The
port scores the same 72684. The e2e test is `#[ignore]`d with that reason.
Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 32 draw
calls and 5537408 triangles, most of them the 412 balls in the point light's
six shadow faces.

A first port of the page as it was before r188 is Kam's (#367); this one keeps
its solver and pointer handling and follows r188's page for the rest.

## Against three's own frames

| comparison | first frame | second | twelfth |
| --- | --- | --- | --- |
| three.js r188 vs its reference JPEG | 72684 of 100000 | 73211 | 75326 |
| this port vs the same JPEG | 72684 of 100000 | 73211 | 75326 |
| this port vs three.js r188, any channel, any difference | 0 | 0 | 0 |

The images are compared at half size, as the e2e compares them. three's second
and twelfth frames ran with `@dimforge/rapier3d-compat` 0.12.0 in place of the
page's 0.21.0. That cannot show in them: the e2e clock stands still, so every
step is zero seconds long and the balls hang where `createBalls()` put them.
The screenshot shows them settled on the floor, which is why three fails it.

## The physics is not Rapier

The page simulates the balls with Rapier, a WebAssembly physics engine.
three-rs has no port of it, and no Rust dependency on it. The example's
`pool.rs` is a small sequential-impulse solver for equal spheres in a box,
with the page's gravity, friction, restitution and timestep. The balls fall,
bounce, pile up and can be pushed, but **they do not follow Rapier's
trajectories, and no comparison with three.js covers them in motion.** The
frames above say nothing about it.

`tests/ssgi_ballpool_frames.rs` holds the solver to what any must do: in
1200 steps of 1/60 s no ball leaves the room, the mean height falls from 3.01
to 1.17, the mean speed ends at 0.04 and the deepest overlap at 0.04 of a
ball 0.8 across. It also checks the pointer's push, the respawn and the
resize.

## What is checked

The shaders, with three's r188 dumps of this page
(`tests/nodes_display_wgsl.rs`):

- `ssgi_ballpool_denoise_matches_three`: `convertToTexture( vec4( gi.rgb,
  ao.r ) )` (`…_m09_rtt.wgsl`) and the first and last passes of
  `temporalDenoise( …, { alpha: true } )` (`…_m11_temporal.wgsl`,
  `…_m13_final.wgsl`). Its middle pass is the text
  `denoise_temporal_cover_matches_three` already checks.
- `ssgi_beauty_matches_three`: the coverage statements of the beauty pass
  (`…_m15_beauty.wgsl`).
- The SSGI and TRAA quads are `webgpu_postprocessing_ssgi`'s, and gated there.

## What is left out

- Rapier, as above.
- Two-finger touch: the page respawns balls on a second touch, and the viewer
  routes the mouse only.
