# `webgpu_volume_lighting_traa`

Status: **green.** 1 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame on this machine is also
1 off. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

The scene of `webgpu_volume_lighting`, with the fog marched at full size in the
scene pass itself. That pass has an `output` + `velocity` MRT, `velocity` as
`rg16float`. A pre pass of the opaque objects gives the march its depth and
`traa()` its reprojection depth. Each ray starts at interleaved gradient noise
that a Halton pair moves every frame, and `traa()` averages the frames. The
graded frame is the first, so it is one march, unblended.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 1 of 100000 |
| this port vs the same JPEG | 1 of 100000 |
| this port vs three's frame here, 800x500, any difference at all | 88 of 400000, 8 of them by more than 8 levels |

The 88 are on the teapot's outline and handle. Their cause was not looked for.

## What was added

| area | what |
| --- | --- |
| `src/nodes/display/traa.rs`, `taau.rs` | the inputs' passes render in the order `setup()` builds them: depth, velocity, beauty |
| `src/addons/halton.rs` | `examples/jsm/math/Halton.js`, which the two nodes had a private copy of |
| `examples/` | `webgpu_volume_lighting_traa.rs` |
| `src/bin/` | the viewer entry and its asset manifest |
| `tests/nodes_volume_wgsl.rs` | the volume's fragment `main()` in the MRT pass, against three's dump (`m12`) |

## What the pixels found

The first graded frame was 104 pixels off: the teapot was lit by the spot
light's white, not its picture. That is what three draws on
`webgpu_volume_lighting`'s first frame, where nothing has updated the shadow
matrix yet (that page's progress doc has the detail). Here three draws the pre
pass first, and its floor updates the matrix before the scene pass begins. The
port's `traa()` asked only for the beauty's pass, so the pre pass was rendered
from inside the scene pass, after the teapot.

## Not checked

The averaged picture: only the first frame was compared with three's.

## Left out

The `Inspector` panel. The example keeps its parameters as fields. The page's
"volumetric intensity" slider writes a uniform that nothing reads, so it has
none.
