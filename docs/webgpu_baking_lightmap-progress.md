# `webgpu_baking_lightmap`

Status: **not ported**, for want of the ray tracer. Everything after it is:
`unwrapUVs()`, `LightMapper`, `SeamStitchGenerator` and `GutterFillGenerator`.
There is no example, no e2e test and no score, for the port or for three.

The page (three.js r188) unwraps a static room into one atlas, traces its
diffuse global illumination on the GPU into a light map, stitches the seams,
fills the gutters and denoises the result.

## What blocks it

`examples/jsm/lighting/RayTracedRadiosity.js` traces its rays with
`three-mesh-bvh/webgpu`, which three.js does not vendor: the page's import map
fetches 0.9.18 from a CDN, and the class says it needs that version or later.
It uses `BVHComputeData` (the hierarchy and vertex attributes as storage
buffers, and the WGSL `raycastFirstHit`, `raycastAnyHit` and
`sampleTrianglePoint`) and `wgslTagFn`.

No copy of 0.9.18 was at hand when this was written (the ones on the machine
were 0.8.3 and 0.9.8, and neither has a `raycastFirstHit`), so three's own page could
not run either. It has no measured score, no WGSL dump and no frame to compare
with, and a port of the tracer would have been checked against nothing.

To continue, put `three-mesh-bvh` 0.9.18 where `tools/dump-webgpu.mjs` can
serve it, then measure three against its reference first. Three lists the page
in `test/e2e/puppeteer.js`' exceptions, under "Need more time to render".

## What the page needs

| piece | state |
| --- | --- |
| `utils/unwrapUVs.js` | ported, `addons::utils::unwrap_uvs` |
| `remapAttribute` of `utils/BufferGeometryUtils.js` | ported, `addons::utils::remap_attribute` |
| `material.lightMap` | ported with `webgpu_baking_shadowmap` |
| `HDRLoader`, `DenoiseNode` | already in the port; not checked against this page's use |
| `three-mesh-bvh/webgpu` | missing |
| `lighting/RayTracedRadiosity.js`, 1001 lines | missing, needs the row above |
| `lighting/LightMapper.js`, 670 lines | ported, `addons::lighting::LightMapper` |
| `utils/SeamStitchGenerator.js`, 742 lines | ported, `addons::utils::SeamStitchGenerator` |
| `utils/GutterFillGenerator.js`, 471 lines | ported, `addons::utils::GutterFillGenerator` |

What is left once the package is there: the storage buffers and WGSL of
`BVHComputeData`, `wgslTagFn`, `RayTracedRadiosity`, the `DenoiseNode` over the
mapper's variance, position and normal textures, and the example itself.

## What is gated

`tests/addons_unwrap_uvs.rs` runs `unwrap_uvs` on the page's Cornell box with
the page's options, and on 19 more scenes, most of them from three's
`test/unit/addons/utils/unwrapUVs.tests.js`. Index, source vertices, face
charts, chart rectangles, density, warning counts and every bit of the `f32`
UVs equal what three's module returns under node
(`tools/unwrap_uvs_reference.mjs`, `tests/fixtures/unwrap_uvs.json`). The
scenes cover both modes, authored UVs, an atlas that overflows, faces lost to
`f32` rounding, and a posed skinned mesh.

The equality was measured on x86-64 Linux. The chart alignment takes `atan2`,
`sin` and `cos` from the platform's library, so another platform may round a
last bit differently.

The three generators run without the tracer in
`tools/dump-pages/baking_pipeline.html`: the page's room, atlas options and
order of passes, with a formula for the irradiance.

- `tests/addons_baking_seams.rs`: the seams, the least-squares systems and the
  charts of five scenes equal three's under node, bit for bit
  (`tools/baking_reference.mjs`).
- `tests/baking_pipeline_wgsl.rs`: the 23 programs against r188's dump, up to
  the naming classes of [`nodes.md`](nodes.md) §8.
- `tests/baking_pipeline.rs`: all maps, with their alphas, one mipmap and the
  lit room, against three's frame. No pixel differed on the machine that made
  the frame.

  The half-float sums, which three falls back to where `FLOAT32_BLENDABLE` is
  missing, give the same light map there to within 2 of 255.

The direct lights of a `LightMapper` cast no shadows in the port, which the
page does not ask for.
