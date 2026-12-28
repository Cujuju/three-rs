# `webgpu_volume_lighting_rectarea`

Status: **ported; three.js misses its own reference here, and the port matches
three.** Three.js r188 scores 912 of 100000 pixels (0.912%) against its own
`examples/screenshots/webgpu_volume_lighting_rectarea.jpg` on this machine,
over the 0.1% limit. The port scores the same 912, so the e2e test is
`#[ignore]`d with that reason. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

Three `RectAreaLight`s with panels for faces stand in a box of drifting smoke,
over a floor of alternating roughness. The box is on layer 10 and is marched by
a `VolumeNodeMaterial` in a quarter-size pass with no depth buffer. That pass is
blurred and laid over the scene, as in `webgpu_volume_lighting`.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 912 of 100000 |
| this port vs the same JPEG | 912 of 100000 |
| **this port vs three's frame here**, 800x500, any difference at all | **0 of 400000** |

Nearly all of the 912 are the edges of the floor's tiles. The floor is one box
2000 units across whose `checker()` repeats 400 times, so where an edge falls
depends on how exactly the GPU interpolates `uv` across it.

## What was added

| area | what |
| --- | --- |
| `src/materials/volume.rs` | `VolumetricLightingModel.directRectArea()` |
| `examples/` | `webgpu_volume_lighting_rectarea.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_volume_wgsl.rs` | the volume's fragment `main()` and the three LTC functions it calls, against three's dump (`m07`) |

`RectAreaLight`, its tables and `LTC_Evaluate_Volume` were already ported for
`webgpu_lights_rectarealight`.

`bayer16`'s image arrives after the first frame, as on `webgpu_volume_lighting`
(its progress doc says why), so the graded frame is marched undithered.

## Not checked

The turned panels: the harness pins the clock, so only the first frame's pose
was compared with three's.

## Left out

The `Inspector` panel. The example keeps its parameters as fields.
