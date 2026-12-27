# `webgpu_storage_buffer`

Status: **ported, not graded.** Three.js r188 scores 818 of 100000 pixels
(0.818%) against its own `examples/screenshots/webgpu_storage_buffer.jpg`
here, over the 0.1% limit, and lists the page in `test/e2e/puppeteer.js`'
exceptions. The port scores the same 818. The e2e test is `#[ignore]`d with
that reason. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

Four storage arrays, `float` to `vec4`, are reversed in place by a compute
kernel once a second and drawn as four bands of 32 bars.

## Against three's own frames

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 818 of 100000 |
| this port vs the same JPEG | 818 of 100000 |
| **this port vs three's frame here**, at 800×500 | **0 of 400000 differ, max channel difference 0** |

Three was captured four times. Three of the four are the frame above. The
fourth scores 13050, because the page had not run the WebGL half's first step
yet when the screenshot was taken: each half steps on its own promise chain.

**Why three misses its reference.** 630 of the 818 pixels are the last bar of
the left half, which is bright in the JPEG and dark here. The other 188 are one
pixel row in each half, at the edge between the white and the blue band, where
the two machines round `uv().y > 0.75` differently. The reversing kernel
runs 64 lanes over 32 elements, and three omits the `instanceIndex >= count`
return in a kernel that has a barrier (`WGSLNodeBuilder`'s compute template),
so lanes 32 to 63 index past the end on both sides of the assignment. A driver
that clamps the index has all of them, and lane 31, write element 31, and
whichever is last wins. The port runs the same kernel and gets the same bar.

## What is gated

| what | where |
| --- | --- |
| both kernels, whole modules, and the material's `colorNode` against the page's dump | `tests/nodes_storage_buffer_wgsl.rs` |
| the arrays after the init, one step, a redraw and a second step | `tests/renderer_storage_buffer.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

The readback test holds element 31 to a value from the array rather than to
one value, because of the race above.

## Divergences

- **The right half is not WebGL.** The page exists to show `setPBO( true )`,
  which has WebGL 2 read a storage array through a texture. The port has no
  WebGL backend; its right half is the WebGPU path again, on its own buffers,
  with the page's darker background. `setPBO()` does nothing on three's
  WebGPU backend and has no counterpart.
- **A frame between two steps is drawn again.** The page draws only when it
  steps. A host that asks for frames continuously gets the last step.
- **The pass timings are not ported.** They are HTML over the canvas, which
  the grader removes. `THREE.GPUTimer` is not used.
