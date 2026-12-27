# webgpu_lod_transition

Branch `r188d-grading`, new at r188.

**Green at 2 pixels of 100000** (limit 0.1%), steady frame 180 ms in a debug
build, for 625 `LOD`s. Three's own frame scores 2 here, and the port's is the
same as three's at every one of the 400000 full-size pixels.

## What was added

| area | what |
|---|---|
| `src/objects/lod.rs` | `LOD.js`: the levels, their hysteresis and the crossfade; `lodTransition` and `lodDither()` read it |
| `src/addons/utils/impostor_atlas.rs` | `ImpostorAtlas.js`: the bake through MRT, the resolve that fills around the silhouettes, the card's position node and the blend of the views |
| `src/addons/utils/impostor_utils.rs` | `impostorBlendLinear`, `impostorBlendDither` |
| `src/addons/objects/impostor.rs` | `Impostor.js` |
| `src/materials/node_material.rs` | the alpha test under `alphaToCoverage`: `smoothstep( alphaTest, alphaTest + fwidth( a ), a )`, and a discard at zero |

## The bake

Three's `Impostor.onBeforeRender` calls `atlas.bake()`, which renders. A hook of
the port gets `&Renderer` and cannot. The bake is an `updateBefore` of the
card's position node and of the atlas' textures instead, which runs at the same
moment, in the shadow pass too. It works in a nested renderer state, so the pass
around it goes on as it was.

## What holds it

- The tests in `impostor_atlas.rs` compare the two resolve quads and the
  impostor's two stages with the dump, as far as the lighting.
- `tests/impostor_frames.rs` renders what the page never shows: the impostor
  over its object from the horizon and from above under both cameras,
  `needsUpdate`, a second bake by hand, a custom output and the dithered blend.

## Divergences

- The options of the bake go to the constructor. Three reads them from fields
  it asks not to change once the atlas is used.
- Every impostor has a copy of the atlas' material under one id, so it is set up
  once. Change the material before the impostors are made.
- `screenRadius` and `shadowScreenRadius` are left out: only three's meshlet
  pipelines read them.
- Inside a `Fn` the port names some locals `nodeVar` where three writes
  `let nodeConst`. The expressions are the same.
