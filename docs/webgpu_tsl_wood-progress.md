# `webgpu_tsl_wood`

Status: **graded, passing.** 23 of 100000 pixels against three.js r188's
`examples/screenshots/webgpu_tsl_wood.jpg` (limit 100), Intel Iris Xe, Mesa
25.3.6, wgpu on Vulkan. Three's own frame, dumped on the same machine with
`tools/dump-webgpu.mjs`, is also 23 from that reference; the port's frame
differs from it in 215 of 400000 full-size pixels, 5 of them by more than 8. A
steady frame is 58 draw calls and 273 377 triangles and builds nothing.

Forty `RoundedBoxGeometry` blocks, ten woods by four finishes, in
`WoodNodeMaterial`, plus one more the page's GUI edits; sixteen
`TextGeometry` labels; and a `CircleGeometry( 40 )` whose `colorNode` is an
antialiased grid that fades out at 30 units. The light is
`san_giuseppe_bridge_2k.hdr` as `scene.environment`, at intensity 2.

## Following the page

`~/src/vendor/three.js/examples/webgpu_tsl_wood.html`, statement for statement,
and `examples/jsm/materials/WoodNodeMaterial.js`, which is
`three_rs::addons::materials::WoodNodeMaterial`. The WGSL of the grain, raw
(`m10`) and coated (`m12`), and of the grid (`m14`) is gated by
`tests/nodes_wood_wgsl.rs` against three's text in
`tests/fixtures/webgpu_tsl_wood/`.

The cell pattern is WGSL text because it is in three: `WoodNodeMaterial.js`
declares `voronoi3d` and `hash3d` with `TSL.wgslFn`, and
`src/addons/materials/voronoi3d.wgsl` is that string. Everything around it is
nodes.

A page port of this example was first proposed by an outside contributor in PR
#367, against an earlier three.js; `tests/renderer_tsl_wood.rs`, which edits
the custom wood and checks the other forty did not move, follows the test
there.

## What it needed

- **A material subclass with its own properties.** Three's grain is one graph
  at module scope, whose uniforms read `material.centerSize` and the rest in
  `onObjectUpdate`, so forty-one materials are two programs.
  `MeshBasicNodeMaterial::subclass` carries such properties and
  `NodeFrame::material` is three's `frame.material`.
- **`clearcoatNode` and `clearcoatRoughnessNode`.** The wood sets
  `clearcoatNode` to the *number* `clearcoat`. For a coated wood that is the
  constant 1. For a raw one it is 0, which is not `null`, so
  `useClearcoat` compiles the coat in, and is false, so `setupVariants()`
  falls back to the `materialClearcoat` uniform. The port does both.

## Not ported

- The Inspector GUI. The values it edits are `App::custom` and the custom
  mesh's `clearcoat_roughness`. Its `clearcoat` slider has no effect on the
  page either: the node is a constant.
- `clearcoatDarken` is carried and unused, as in three, where the shared
  `colorNode` multiplies by the raw finish's 1 for every material.
