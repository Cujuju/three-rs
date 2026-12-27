# `webgpu_baking_lightmap`

Status: **not ported.** One of its add-ons is: `unwrapUVs()`. There is no
example, no e2e test and no score, for the port or for three.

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

No copy of 0.9.18 was at hand when this was written, so three's own page could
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
| `lighting/LightMapper.js`, 670 lines | missing, needs no ray tracing itself |
| `utils/SeamStitchGenerator.js`, 742 lines | missing, needs no ray tracing |
| `utils/GutterFillGenerator.js`, 471 lines | missing, needs no ray tracing |

The last three could be ported and gated against three without the tracer, from
a small page that feeds them a map of its own.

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
