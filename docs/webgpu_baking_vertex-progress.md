# `webgpu_baking_vertex`

Status: **not started.** No example, no e2e test and no score, for the port or
for three.

The page (three.js r188) bakes global illumination into vertex colours: every
sweep traces eight rays from a random point of each triangle, adds what they
find up at the triangles' vertices, and copies the result to the meshes.

## What blocks it

Its `trace` and `getPoint` functions come from `three-mesh-bvh/webgpu` 0.9.18
(`BVHComputeData`, `rayStruct`, `rayIntersectionResultStruct`, `wgslTagFn`),
which the page fetches from a CDN and three.js does not vendor. No copy was at
hand (0.8.3 and 0.9.8 were, which have no `raycastFirstHit`), so three's own page could not run, be measured or be dumped. See
[`webgpu_baking_lightmap`](webgpu_baking_lightmap-progress.md), which is blocked
by the same package and says how to continue.

## What the page needs

- The hierarchy over the welded triangles with `position`, `normal` and `face`
  as `vec4f` attributes, `raycastFirstHit` and `sampleTrianglePoint`.
- The page's own three kernels, `gather`, `project` and `fill`, and one more per
  mesh that copies its colours into a storage-backed `color` attribute, run in
  that order in one `renderer.compute()` call for 128 sweeps.
- No add-on beyond `OrbitControls`.

Three lists the page in `test/e2e/puppeteer.js`' exceptions, under "Need more
time to render".
