# `webgpu_compute_birds`

Status: **ported, not graded.** Three.js r188 scores 477 of 100000 pixels
(0.477%) against its own `examples/screenshots/webgpu_compute_birds.jpg` here,
over the 0.1% limit. The port scores the same 477. The e2e test is `#[ignore]`d
with that reason, as `webgpu_postprocessing_ssr_mirror`'s is. Measured on an
Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is two compute passes, 3
draw calls and 25557 triangles.

8192 instanced birds of three triangles each. `Birds Velocity` steers every bird
by every other and away from the pointer's ray; `Birds Position` moves it and
turns its wing phase; the bird's `vertexNode` reads the three storage buffers.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 477 of 100000 |
| this port vs the same JPEG | 477 of 100000 |
| **this port vs three's frame here**, every channel at 800×500 | **0 of 400000 differ** |

The 477 are single pixels at the edges of birds, all over the flock, each a
pixel or two wide. The reference was last taken on lavapipe (#33346).

## What is gated

`performance.now()` is pinned, so `deltaTime` is 0 in the graded frame: every
force is multiplied away and only the speed limit acts. The rest is gated here:

| what | where |
| --- | --- |
| both kernels, the bird's two stages and the sky's, against the page's `m00`–`m05` | `tests/nodes_compute_birds_wgsl.rs` |
| the ray, the pull to the centre, separation, alignment, cohesion, the zone's edge, the speed limit and the phase, with a step of 0.1 s | `tests/renderer_compute_birds.rs` |
| no build or upload on a steady frame | the steady-frame strip of `tests/e2e/main.rs` |

## What the renderer gained

- `positionView` in the fragment stage of a material with a `vertexNode`, which
  the fog here reads (`docs/nodes.md` §101.1).
- `StorageArray::set_name()` (`docs/nodes.md` §101.2).

## Divergences

- **The GUI is not ported.** Its three sliders' uniforms are fields of `Flock`.
- **`freedom` and `now` are left out.** The page declares both uniforms and no
  shader reads either.
- **`new THREE.NodeMaterial()` is a `MeshBasicNodeMaterial`** with a black
  `colorNode`, which is what a `NodeMaterial` with no `color` draws. The WGSL is
  the same.
- **`requiredLimits: { maxStorageBuffersInVertexStage: 3 }` has no
  counterpart.** The device's default here already allows it.

Kam's PR #367 ported this page first; the first case of
`tests/renderer_compute_birds.rs` is from it.
