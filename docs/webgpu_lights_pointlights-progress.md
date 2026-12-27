# webgpu_lights_pointlights

Status: **ported, not graded.** Three.js r188 scores 208 of 100000 pixels
(0.208%) against its own `examples/screenshots/webgpu_lights_pointlights.jpg`
on this machine, over the 0.1% limit. The port scores the same 208. The e2e
test is `#[ignore]`d with that reason. Three does not list the page in
`test/e2e/puppeteer.js`' exceptions, so on its own runner it passes. Measured
on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 208 of 100000 |
| this port vs the same JPEG | 208 of 100000 |
| **this port vs three's frame here**, three's comparator | **0 of 100000** |
| the same at 800×500, byte for byte | **0 of 400000** |

The 208 pixels are scattered over the head, whose triangles are each a
tetrahedron smaller than a few pixels: which sample falls in which facet is the
rasteriser's choice. That is the likely cause, not a tested one.

## What the page needed

Nothing in the library. `ObjLoader`, `PointLight`, the Phong material and
`positionNode` were all there.

## What is gated

| what | where |
| --- | --- |
| `material.positionNode` against the page's `m02` | `tests/nodes_lights_pointlights_wgsl.rs` |
| nothing built or uploaded from the second frame on | `steady_frame_builds_nothing` in `tests/e2e/main.rs` |

## The page's details

* `Math.random()` is drawn twice per triangle, time then seed. Three's grader
  keeps UUIDs off the seeded sequence, so the geometry's are its first draws.
* `distance( positionLocal, modelWorldMatrixInverse.mul( effector ) )` is a
  distance of `vec4`s: the product is one, so `positionLocal` is widened.
* The head is loaded synchronously, after the lights exist, where the page's
  loader callback would run.
