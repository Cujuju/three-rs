# `webgpu_compute_particles_snow`

Status: **graded.** 6 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame on this machine scores
the same 6, and the port's frame is pixel-identical to it at the full 800x500
(0 differing pixels, max channel difference 0). Intel Iris Xe, Mesa 25.3.6,
wgpu on Vulkan.

100000 flakes fall on a tree. An orthographic camera above the scene draws it
with `scene.overrideMaterial` writing `positionWorld.y` into a 1024x1024 red
half-float target; the update kernel reads the texel under each flake and
writes the flakes that have landed into a second buffer. A second mesh draws
that buffer on the layer the collision camera sees, so snow lands on snow. The
frame is the scene pass, a blur of it, a vignette, and a pass of the teapot
alone with its own blur.

## Reconciling with the plans

There is no scout plan. The page was first ported by Kam in pull request 367,
against the r187 pin and without a merge; this is that port on r188. Two
things in it were put right: the random generator starts at the page's first
draw, and the collision material has the page's `NoBlending` and
`fog = false`. Three's WGSL is in
`tests/fixtures/webgpu_compute_particles_snow/`, verbatim from
`tools/dump-webgpu.mjs`.

## What was added

| area | what |
| --- | --- |
| `src/renderer/mod.rs` | the override material takes its source's `positionNode`, `alphaTest`, `alphaMap` and `transparent`, as `Renderer.renderObject()` gives them |
| `examples/` | `webgpu_compute_particles_snow.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/renderer_override_material.rs` | what the override takes, one source each |
| `tests/snow_frames.rs` | 200 steps of the simulation: flakes settle on the ground, stay there, and settle on each other |
| `tests/nodes_compute_particles_wgsl.rs` | both kernels whole, the settled flakes' override program, and the flakes' and the floor's `DiffuseColor`, against three's text |

## What the pixels found

Nothing, and they could not have. The port drew an object with the override
material where its geometry is, not where its `positionNode` puts it, so every
settled flake was at the origin of the collision pass and no flake ever landed
on another. The graded frame is the first step, before the kernel's result is
in any collision pass. `tests/snow_frames.rs` fails without the change to the
renderer: 0 flakes on snow, against 13.

## What is not ported

- The inspector: `.toInspector()` and the names it shows.
- `pass( teapotTree, camera )` over an object that is not a scene. The
  example's teapot pass has a scene of its own, with a second mesh over the
  same geometry.
- `material.toneMapped`. The page sets it to `false` on a material that is
  only drawn into a render target, where nothing is tone mapped.
