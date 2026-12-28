# `webgpu_custom_fog`

Status: **graded, passing.** 28 of 100000 pixels differ from three.js r188's
own `examples/screenshots/webgpu_custom_fog.jpg`, the same 28 that three.js
itself differs by on this machine. Measured on an Intel Iris Xe, Mesa 25.3.6,
wgpu on Vulkan. The first frame is 6 draw calls and 21050561 triangles, the
shadow map included; a frame after it is 4 calls and 10526273 triangles.

An eroded valley under an instanced forest, with a noise-driven height fog
that burns the ridges out into a sky gradient.

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 28 of 100000 |
| this port vs the same JPEG | 28 of 100000 |
| **this port vs three's frame here**, the grader's comparison | **0 of 100000** |
| this port vs three's frame here, 800×500, any difference | 118 of 400000, 70 of them by more than 2 levels, 20 at most |

## What the page needed

- `generators/TerrainGenerator.js` and `generators/ForestGenerator.js`, as
  `addons::generators`. `addons_generators` hashes their buffers against what
  the JavaScript returns.
- `MathUtils.seededRandom()`, as `SeededRandom`: a stream the caller holds
  where three keeps one module-wide seed.
- `LightShadow.autoUpdate` and `needsUpdate`, as `ShadowBaseNode.updateBefore()`
  reads them. The page draws its map once per sun position, and
  `renderer_shadow_update` covers the flags.
- `PMREMGenerator.fromScene()` into a target it already filled, as
  `PmremEnvironment::rebuild_from_scene`, for the sun and sky controls.

`normalWorld` is not one value on this page. The background sphere is
`BackSide`, so its gradient reads the negated normal, and the terrain's
`flatness` reads the geometry's normal under the bump and the bumped one in
the colour. The port resolves `normal_world()` where it is called, so both are
built inside an argument-less `Fn()`, which runs in the material's setup.

## Against the dump

`nodes_custom_fog_wgsl` compares what each stage computes, expression by
expression, over `tests/fixtures/webgpu_custom_fog/`. Which values are cached,
and the order of the statements and of a product's factors, are left out.

| three's module | gate |
| --- | --- |
| `m10` fragment, the background | normal and output |
| `m15`, `m16`, the terrain | every built-in varying, the surface, the fog, the output |
| `m17`, `m18`, the forest | the same |

The port runs a `positionNode` before the instance matrix and three after it
(`docs/nodes.md` §10). The forest's cull multiplies by 0 or 1, so a culled tree
is a point either way, and the gate moves that one statement.

## What is left out

- The inspector's GUI. Its settings are public fields and methods on the
  example's `App`, and `custom_fog_settings_change_the_frame` drives them.
- The page has no web-gallery entry yet; it runs in the native viewer as
  `custom_fog`.
