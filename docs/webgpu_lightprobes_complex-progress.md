# `webgpu_lightprobes_complex`

Status: **graded, 0 of 100000 pixels.** At 800×500, before the grader
downscales, 0 of 400000 pixels differ from three.js r188's own frame here.
Three scores 0 against its reference too. Measured on an Intel Iris Xe, Mesa
25.3.6, wgpu on Vulkan.

Two furnished rooms with a doorway between them, a warm point light in one and
a cool one in the other. Each has a `LightProbeGrid` of 6×6×6 probes, and the
two are baked in turns, pass by pass, so that each bounce also carries the
other room's light.

## What the page needed

Everything but `Material.shadowSide` was there from
[`webgpu_lightprobes`](webgpu_lightprobes-progress.md). The divider and the
golden sphere set it to `FrontSide`: `MeshBasicNodeMaterial::shadow_side`,
which `shadow_material_for` puts before the side it would pick itself.

## What is gated

| what | where |
| --- | --- |
| the side a shadow is cast from, with and without `shadow_side` | `tests/nodes_shadow_filters.rs` |
| the frame, and no build or upload from the second frame on | `tests/e2e/main.rs` |

## Divergences

- **The DOM is not ported.** The `Light Probes` panel is the example's
  `App::params`, as on `webgpu_lightprobes`.
