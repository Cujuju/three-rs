# `webgpu_compute_water`

Status: **graded, passing.** 0 of 100000 pixels against
`examples/screenshots/webgpu_compute_water.jpg` (limit 0.1%), which is also what
three.js r188 itself scores here. Measured on an Intel Iris Xe, wgpu on Vulkan.

A pool of 128² heights with a hundred rubber ducks on it. Two copies of one
kernel take turns, each reading the heights the other wrote, and a third floats
the ducks. The water's vertex stage reads whichever buffer was written last and
takes its normal from the neighbours.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 |
| this port vs the same JPEG | **0 of 100000** |
| **this port vs three's frame here**, every channel at 800×500 | **identical** |
| heights and ducks sampled after 20, 40 and 60 steps, port vs three | equal to 1e-5 |

## What is gated

The page steps on every second frame, so the graded frame shows the heights and
the ducks as they were filled: no kernel has run. The rest is gated here:

| what | where |
| --- | --- |
| the three kernels and the water's vertex stage, against three's modules; what a duck reads of its buffer | `tests/nodes_compute_water_wgsl.rs` |
| the pointer's push on still water and a duck at the edge, one step worked out by hand | `tests/renderer_compute_water.rs` |
| sixty of the page's own steps, against three's | the same file |
| a drag through the page's own pointer handlers | the same file |
| no build or upload on a steady frame | the steady-frame strip of `tests/e2e/main.rs` |

The page's first frame compiles no kernel, so the kernels' fixtures come from
three running `tools/dump-pages/compute_water.html`, the page's own text with a
`render()` that dispatches all three. The sixty steps' numbers come from the
same page with that dispatch in a loop and the buffers read back.

## What the renderer gained

- `Renderer::compute_workgroups()`, three's
  `renderer.compute( kernel, [ x, y, z ] )` (`docs/nodes.md` §11.1).
- A number as the condition of `select()` or `If()` is built as a `bool`, as
  three builds it. It was written as it came, which is no WGSL.
- `StructArray::set_name()`.

## Divergences

- **`positionNode` runs before the instance matrix**, as it does everywhere here
  (`docs/nodes.md` §8). The page never sets the ducks' matrices, so they are
  the identity and nothing changes.
- **The pointer is for the host to deliver.** `pointer_down()`,
  `pointer_move()` and `pointer_up()` are the page's handlers. `viewer` sends a
  drag to the orbit controls only, so there it always turns the camera.
- **The GUI is not ported.** Its controls are `Water`'s uniforms, `App::speed`,
  `set_ducks_enabled()` and `set_wireframe()`.
