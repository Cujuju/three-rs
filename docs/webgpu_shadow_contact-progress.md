# `webgpu_shadow_contact`

Status: **green.** 3 of 100000 pixels against r188's screenshot, threshold 0.1%.
three.js itself scores the same 3 on this machine, and the port's full-size
frame equals three's own in every pixel. Intel Xe, wgpu on Vulkan.

A contact shadow, with no light. An orthographic camera under the meshes looks
up, and `scene.overrideMaterial` writes how near each one is to the floor into
the alpha of a 512² target. `gaussianBlur()` softens it and a plane shows it:

```js
depthMaterial.opacityNode = float( 1 ).sub( depth ).mul( uDarkness );
const blurredShadow = gaussianBlur( texture( renderTarget.texture ), uBlur, 4 );
shadowPlaneMaterial.opacityNode = blurredShadow.a.mul( uShadowOpacity );
```

## What was added

| area | what |
| --- | --- |
| `src/renderer/mod.rs` | `override_material`: what the override material takes from each object, `docs/nodes.md` §103 |
| `src/nodes/tsl.rs` | `depth()` |

## Divergences

* The page puts `shadowCamera` in `shadowGroup`. An `OrthographicCamera` has no
  parent here, so it is given the group's height.
* `blurred_shadow.render()` is called between the two renders. Three calls the
  node's `updateBefore()` from inside the second.
* The panel is not ported. Its values are fields of the example's `App`.

## What the pixels do not find

The screenshot has the default settings only. A second frame was compared with
three's own, from an edited copy of the page given to
`tools/dump-webgpu.mjs --html`: blur 8, darkness 2, shadow opacity 0.7, a blue
floor of opacity 0.6 and the camera wireframe. It is equal in every pixel.

`tests/renderer_override_material.rs` checks the height in the target, that the
shadow is on the floor, and that the settings change it.

## Frames

Frames 2 and 3 build and upload nothing.
