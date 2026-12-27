# webgpu_color_grading

Branch `r188d-grading`, new at r188.

**Green at 19 pixels of 100000** (limit 0.1%), steady frame 5 ms. Three's own
frame scores 19 here too.

## What was added

| area | what |
|---|---|
| `src/addons/inspector/color_grading/lut_math.rs` | `LUTMath.js`: the spline, the HSV pair, the table sample, the `.cube` writer, and `LUTPresets.js` |
| `src/addons/inspector/color_grading/mod.rs` | `ColorGrading.js`'s module pipeline (`load`, `generate3DLUTData`) and its live grading of a `RenderPipeline` |
| `src/textures/data3d_texture.rs`, `src/nodes/builder.rs` | `isUnfilterableFormat()`: a 32-bit float volume is filtered when the device can |
| `tests/color_grading/` | `gen.mjs`, which runs three's extension in Chrome, and `oracle.json` |

## A pass that was wrong

The page first passed at 21 pixels with its table read at the nearest texel.
`Data3DTexture` called every `rgba32float` volume unfilterable, whatever its
filters, so `lut3D()` became a `textureLoad`. 397914 of the 400000 full-size
pixels were off, by up to 8 levels, which is under the grader's tolerance.
`webgpu_postprocessing_3dlut` could not see it: its tables are 8-bit.

Three tests hold it now: the `FloatType` case in `tests/lut_3d_frames.rs`,
`lut_3d_after_tone_mapping_matches_three` in `tests/nodes_display_wgsl.rs`,
and the comparison below.

## What the score does not find

The rung grades one preset through its exported table. The page's three views
were compared at 800x500 with three's own, from `tools/dump-webgpu.mjs --html`
on a copy of the page that starts in that view. No pixel is more than one
level away in any of them:

| view | pixels that differ, of 400000 |
|---|---|
| exported table, Cinematic Teal & Orange | 253 |
| original | 88 |
| live, Cyberpunk Neon | 170 |

`tests/addons_color_grading.rs` compares all six presets' 32³ tables and
`.cube` texts with three's, bit for bit, and each module alone.
`tests/color_grading_frames.rs` switches the views over frames.

## Divergences

- Three's extension finds the pipeline by hooking `RenderPipeline.render()`.
  The port is handed the renderer and the pipeline.
- `Inspector` has no panel here, so the page keeps the `ColorGrading` itself
  and calls `update()` where the inspector would.

## Left out

- The panel: cards, wheels, curve editor, and drag to reorder.
- The PNG strip export, `parseCubeFormat()` and the imported-table module's
  file reading, and the saved-settings JSON.
- Grading a page that has no `RenderPipeline`, for which three makes one and
  replaces `renderer.render`.
