# webgpu_postprocessing_sss

Branches `sss-node` (the port, at r185) and `r188b-sss` (r188 and the rung).

**Graded since r188**, which took the page off three's e2e exception list.
On this machine three's own frame is 44 of 100000 pixels (0.044%) off its
reference, under the 0.1% limit, so the rung is a plain one.

What the rung needs of the first frame, all of it three's:

- **`frameId` 2.** `setAnimationLoop()` runs one `NodeFrame.update()` before
  the first callback. `SSSNode` takes its temporal offset from the id and
  bakes it into its shader.
- **No TRAA jitter.** `TRAANode.setup()` registers the callback that jitters
  the camera while the pipeline builds in its first render, too late for that
  frame. The port's `TraaNode` leaves its first frame unjittered too.

Measured stage by stage against three's canvas at 800x500, with the page's
`outputNode` changed in both: the SSS texture alone, the scene pass without
the shadow context and the scene pass with it are byte-identical. **The whole
page is 44 pixels (0.044%) off the reference, as many as three is, and the rung
passes.** No frame after the first uploads a texture, in the port
or in three, and both create nothing from the fourth frame on.

## The shaders

three's r188 dump of the page has 13 WGSL modules, for the materials below.

| modules | material | gated |
|---|---|---|
| m00 / m01 | `ShadowMaterial` (shadow-map depth pass) | no (existing shadow path) |
| m02 / m03 | the statue in the pre-pass (velocity MRT) | no |
| m04 / m05 | **the SSS quad** | **yes**: `sss_matches_three`, fragment body |
| m06 | mipmap blit | no (renderer internal) |
| m07 / m08 | the statue in the scene pass | no |
| m09 / m10 | **the ground in the scene pass, with the shadow context** | **yes**: `sss_shadow_context_matches_three`, fragment body |
| m11 | TRAA resolve | the TRAA page's gate |
| m12 | the pipeline's output quad | no (existing) |

The statue's materials are glTF Standard materials with nothing SSS-specific
beyond the context. The ground gate covers the context's multiply, and the
statue takes it through the same `setup_light` path.

The ground gate fingerprints the port's WGSL as it is. It also checks that
each lighting accumulator is zeroed once, right above the statement that
first uses it, as in three's dump. Before issue #281 was fixed, the Phong
flow emitted the zero of `irradiance`, `directDiffuse`, `directSpecular` and
`indirectDiffuse` twice in a row, and the gate dropped adjacent repeated lines
to get past it.

## What else is checked

- **The frames.** `tests/sss_frames.rs` runs on the GPU. A unit box sits on
  a floor, 64×64, with a directional light behind it and the SSS texture as
  the pipeline's output. The test checks that:
  - the sky keeps the white clear;
  - a band of floor in front of the box is black at `shadowIntensity` 1 and
    mid-grey at 0.5, with no pixel below that (no NaN);
  - a sub-pixel `maxDistance` occludes nothing;
  - a `thickness` of 0.0001 takes the box's face for a surface the rays
    pass behind, so the band goes;
  - `quality` 1 occludes more than three's 0.5, and 0.1 less than half as
    much;
  - temporal filtering and half resolution keep the band;
  - with the shadow context, a Phong floor's beauty is unchanged wherever
    the SSS is white and darker in the band;
  - clearing the context restores the plain frame;
  - a floor that does not receive shadows is unchanged by the context.
- **The page.** `examples/webgpu_postprocessing_sss.rs` builds the page's
  initial state and runs in the viewer (`viewer postprocessing_sss`, or
  `--headless --frames 40`).

## What is left out

`docs/nodes.md` §71.3 lists what the node leaves out: an orthographic
camera, a logarithmic depth buffer, and the quad's shared context. The
example's module docs cover what the page does differently:

- the model loads synchronously;
- the inspector GUI is not ported.

The page is not in the browser shell yet, and it has no web manifest: see
`web/README.md`, "Adding an example".

## Merge note

`gtao-denoise` (#267) added `builtinAOContext` as `PassNode::set_context_ao`,
the AO twin of this branch's `set_context_shadow`: a `PassState` field that
the pass hands to a `Renderer` field for the length of its render. It landed
on `main` first, and the merge of `main` into this branch keeps both contexts
side by side in `src/renderer/pass.rs` and `src/renderer/mod.rs`; neither
replaces the other. `docs/nodes.md` has GTAO at §64 and SSS at §71.
