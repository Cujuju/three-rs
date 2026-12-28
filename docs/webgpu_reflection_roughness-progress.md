# webgpu_reflection_roughness

Branch `r188c-reflection`.

**Green at 0 pixels of 100000** (limit 0.1%) against three.js r188, whose own
frame also scores 0 on this machine. The port's full-size frame differs from
three's by at most 4 of 255. 12 draw calls, 4077 triangles.
That is the first frame, which also converts the equirectangular background to
a cube (6 calls, 72 triangles); every later frame is 6 calls, 4005 triangles.

## What the score covers

A uv-grid box under an `UltraHDRLoader` environment, over a metallic floor.
The floor's colour is `textureBicubic( reflection, roughness )` of
`reflector( { resolutionScale: .5, bounces: false, generateMipmaps: true } )`,
where `roughness` is a scrolling Perlin texture. The graded frame is the first
one, at time 0. The rung asserts that the reflector's target is 400×250 on the
800×500 page.

`tests/nodes_reflection_wgsl.rs`' `roughness_floor_matches_three` compares the
floor's shaders with three's dump (`m13`, `m14`): the vertex stage as a set of
lines, the fragment line by line down to the emissive term. The environment
after it, and the box (`m11`, `m12`), are covered by the pixels only.

## What the page needed

The reflector's mip chain, and `ReflectorNode::bicubic()` to read it
(`docs/nodes.md` §55.5). Everything else was already ported.

## Divergences

- Three keeps `screenUV.flipX()` in a const that the port writes out at its one
  use.
- `scene.environment` is prefiltered by the example, once it has a renderer.

## Left out

- The page's `Inspector`, which has no controls of its own here.
