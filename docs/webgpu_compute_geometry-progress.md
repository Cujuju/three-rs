# `webgpu_compute_geometry`

Status: **graded, 0 of 100000 pixels** against
`examples/screenshots/webgpu_compute_geometry.jpg` (limit 0.1%). Three.js r188
also scores 0 here. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A
frame is one compute pass (two on the first), 3 draw calls and 19669 triangles.

The Lee Perry-Smith head, whose vertices are springs. `Jelly / Update` is the
material's `geometryNode`: it pulls the vertices near the pointer towards it and
every vertex back to its rest position, and writes the geometry's
`storagePosition` attribute, which `positionNode` reads. `Jelly / Initialize`
fills that attribute once, from `onInit`.

## Against three's own frame

| comparison | result |
| --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 |
| this port vs the same JPEG | 0 of 100000 |
| **this port vs three's frame here**, every channel at 800×500 | **0 of 400000 differ** |

## What is gated

There is no pointer in the graded frame, so the springs are at rest in it. The
rest is gated here:

| what | where |
| --- | --- |
| both kernels, the head's two stages and the background's fragment stage, against the page's `m01`–`m05` | `tests/nodes_compute_geometry_wgsl.rs` |
| the pinch, the brush's reach, the spring, the damping, and `onInit` running once, by hand-worked steps | `tests/renderer_compute_geometry.rs` |
| one dispatch per frame, and picking the head with the pointer moving what is drawn | the same file |
| no build or upload on a steady frame | the steady-frame strip of `tests/e2e/main.rs` |

## What the renderer gained

- `geometry_node` on the material, and a compute node with no value
  (`docs/nodes.md` §101.3).

## Divergences

- **`jelly()` runs when the material is made**, not when it is first built, and
  is given the mesh in place of the builder's `geometry` and `object`. It gives
  the mesh a copy of its geometry with the new attribute.
- **The rest positions are a storage buffer of their own.** `storage(
  geometry.attributes.position )` has three bind the vertex buffer itself, which
  it lays out at a `vec4` stride because of it. The port uploads a second,
  padded copy. The WGSL is the same.
- **The GUI is not ported.** Its four sliders' uniforms are fields of `Jelly`.

Kam's PR #367 ported this page first, with the kernel as the `positionNode`; the
structure of this one follows it.
