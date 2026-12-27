# `webgpu_materials_envmaps_bpcem`

Status: **ported, not graded.** three.js r188 scores 2678 of 100000 pixels
(2.678%) against its own `examples/screenshots/webgpu_materials_envmaps_bpcem.jpg`
here, over the 0.1% limit. The port scores 2683. The e2e test is `#[ignore]`d
with that reason. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.

A polished lava floor between brick walls and two area lights. The room is
captured once into a cube, and the floor reads its PMREM with a box projection:

```js
material.envNode = pmremTexture( renderTarget.texture, getParallaxCorrectNormal( reflectVector, … ) );
```

## Against three's own frame

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 2678 of 100000 |
| this port vs the same JPEG | 2683 of 100000 |
| this port vs three's frame here, at 800×500 | 42124 of 400000 differ, 6 by more than 1, none by more than 2 |

**Where three misses its reference.** Almost all of it is two patches of the
floor, in the corners by the back wall. The reference shows the dark lava
pattern there, as it does along the near edge; three and the port both reflect
the wall. Why the machine that made the JPEG differs is not known.

## What was added

| area | what |
| --- | --- |
| `src/materials`, `src/renderer` | `env_node`, a material's own `envNode`, `docs/nodes.md` §105 |
| `src/loaders/icc.rs` | an image's ICC profile, applied where `ImageLoader`'s browser applies it, §105.1 |

## Divergences

* `PMREMNode.updateBefore()` is `App::environment.update()`, called before the
  frame is rendered.
* The panel is `set_box_projected()` and `App::roughness`.

## Checked

* `tests/nodes_display_wgsl.rs` compares the floor's whole fragment `main()` with
  three's dump: calls, constants, control flow and bindings.
* `src/loaders/icc.rs` checks the conversion against texels Chromium decoded.

## Frames

Frames 2 and 3 build and upload nothing.
