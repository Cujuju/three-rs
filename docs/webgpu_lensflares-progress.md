# webgpu_lensflares

Branch `r188d-grading`, new at r188.

**Green at 15 pixels of 100000** (limit 0.1%), steady frame 34 ms in a debug
build, for 3000 boxes. Three's own frame scores 15 here too, and the two are
the same at every one of the 400000 full-size pixels.

## What was added

| area | what |
|---|---|
| `src/addons/objects/lensflare_mesh.rs` | `LensflareMesh.js`: the three node materials, the occlusion test and the elements |
| `src/renderer/mod.rs` | what a hook may ask of the open pass: `renderObject()` and `copyFramebufferToTexture( texture, position )`, queued ahead of the hook's object; `Renderer::pixel_ratio()` |
| `src/renderer/screen_reads.rs` | a framebuffer copy of a region, which splits the pass as the whole-frame copy does |

## How a hook draws

Three's `onBeforeRender` runs with the pass open, so `LensflareMesh` draws and
copies at once. The port calls every hook before it records the pass. The
hook's calls are queued with the place of its object in the pass and carried
out there, in order. Both calls are `pub(crate)`: a page's own hook still
cannot draw.

## What holds it

- `the_materials_match_three` compares the six WGSL modules with the dump.
- `tests/lensflare_frames.rs` renders what the page never shows: a hidden and a
  half hidden light, a light off the screen and behind the camera, the tested
  pixels put back bit for bit, and a second frame.

## Divergences

- Three's page gives a flare `light.color` itself, and the flare converts it in
  place on its first draw, so from frame two the *light* is darker. The port
  does the same through `LensflareColor::Light`. It can be seen only in a
  second frame: the graded frame has the unconverted light.
- A copy that would leave the framebuffer is skipped. Three's screen cull
  already keeps the flare from asking for one.

## Left out

- `FlyControls` is made and updated, but the viewer sends it no input yet: its
  hosts know only `OrbitControls`.
