# webgpu_reflection

Branch `r188c-reflection`.

**Green at 0 pixels of 100000** (limit 0.1%) against three.js r188, whose own
frame also scores 0 on this machine. 10 draw calls, 500783 triangles.

## What the score covers

A tree of instanced boxes, grown by a recursive function from the seeded
`Math.random()`, stands on a checkerboard floor. The floor's emissive term is
`reflector( { resolutionScale: 0.2 } )`, read at a uv its normal map bends. The
scene pass is blurred along its own linear depth and vignetted with
`blendOverlay()`. The graded frame is the first one. The rung asserts that the
reflector's target is 160×100 on the 800×500 page.

`tests/nodes_reflection_wgsl.rs` compares the example's materials with three's
dump, line by line:

| test | fixture | dump |
|---|---|---|
| `tree_vertex_matches_three` | `tree.vertex.wgsl` | `m04` |
| `tree_fragment_matches_three` | `tree.fragment.wgsl` | `m05` |
| `the_tree_casts_the_shadow_of_its_position_node` | `tree_shadow.vertex.wgsl` | `m02` |
| `floor_matches_three` | `floor.vertex.wgsl`, `floor.fragment.wgsl` | `m07`, `m08` |

The two fragments are compared up to where the lighting starts. The blur
(`m10`, `m11`) and the output pass (`m12`) are covered by the pixels only.

## What the page found

**A caster's `positionNode` did not reach its shadow.** `Renderer.renderObject()`
gives the shadow pass' override material the source material's `positionNode`.
`shadow_material_for()` left it out, so all the tree's boxes drew the same unit
box at the origin and the tree cast no shadow: 2522 pixels.

## Divergences

- `gaussianBlur( scenePassColor )` gets its `directionNode` afterwards in the
  page and as an argument here.
- The two tweens are one function of the clock. The page uses tween.js.

## Left out

- A caster's `depthNode`, which the same branch of `Renderer.renderObject()` also
  carries over. (`material.castShadowPositionNode`, from that branch too, is
  `cast_shadow_position_node`.)
- The page's `Inspector` and its resize handler.
