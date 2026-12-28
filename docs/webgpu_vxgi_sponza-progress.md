# `webgpu_vxgi_sponza`

Status: **not started.** There is no example and no rung.

The page fetches its model, `Sponza`, from KhronosGroup's glTF-Sample-Assets
repository at run time. It is not in the three.js checkout, which is the only
place the examples and the ladder read assets from, and it was not on the machine
this was worked on. Three does not grade the page either: `webgpu_vxgi_sponza` is
in the exception list of `test/e2e/puppeteer.js`, under pages that need more time
to render.

## What it would use

The volume, the gather, the indirect diffuse context and TRAA are those of
[`webgpu_vxgi`](webgpu_vxgi-progress.md). The page differs in:

- a `DirectionalLight` with a 2048 shadow map. `tests/vxgi_frames.rs` checks a
  directional light's injection on the Cornell box, not at this scale;
- an `AmbientLight`, dimmed by the AO in the context's alpha;
- `SkyMesh` as the background. The volume leaves it out, as three does;
- textured triangles, whose colours the collector looks up in a 64x64 copy.
  Three makes that copy with the browser's filter and the port with an area
  average (`docs/nodes.md` §100.3), so voxel colours may differ slightly here;
- alpha-tested foliage and `FirstPersonControls`.

## What is needed

The Sponza glTF, in a place the examples can read it from, and a decision on
whether a page with an asset outside the three.js checkout belongs in the
ladder. Three's own frame should be measured against its screenshot first.
