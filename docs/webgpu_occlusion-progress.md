# `webgpu_occlusion`

Status: **green.** 0 of 100000 pixels against three.js 5f610f5's own
`test/e2e/image.js`, threshold 0.1%. Three's own frame for the page also scores
0 on this machine. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. Steady frame
1.9 ms (release), 3 draw calls, 963 triangles.

A green `MeshPhongNodeMaterial` plane (`DoubleSide`) in front of a yellow Phong
sphere, under an `AmbientLight` and a `DirectionalLight`, with MSAA. The sphere
has `occlusionTest = true`. The plane's `colorNode` is the page's
`OcclusionNode`, an `updateType = OBJECT` node whose `update( frame )` writes
blue into its uniform while `frame.renderer.isOccluded( sphere )` is false, and
green once it is true.

## Why the graded frame is blue

The sphere is behind the plane from the first frame, but an occlusion query's
answer is read back asynchronously. three maps the *previous* frame's
read-back buffer, so the first answer reaches `update()` on frame three at the
earliest. The grader takes frame one, where the plane is blue, as three's
screenshot shows.

That means the graded image cannot tell working queries from missing ones.
`tests/renderer_occlusion.rs` checks the behaviour directly, from the page's
own frame loop:

- the plane's centre is blue on frames one and two and green on frames three
  to six;
- with the sphere moved in front of the plane, the plane stays blue for six
  frames. This separates a query that counted samples from one that was never
  recorded;
- with a second camera behind the plane taking turns with the page's on one
  scene and one canvas, the plane turns green for the first and stays blue for
  the second. r188 keeps the results per camera (`c46746f581`).

## What was added

| area | what |
| --- | --- |
| `src/renderer/occlusion.rs` | query sets per scene, camera and render target, the resolve and read-back buffers, the async map and its collection into `occluded` |
| `src/renderer/mod.rs` | `record_pass()` begins and ends queries on the `lastOcclusionObject` walk; `draw()` hands the occlusion results to the object uniforms; `render()` polls when a map is outstanding |
| `src/core/object3d.rs` | `occlusion_test` |
| `src/nodes/node.rs`, `tsl.rs` | `NodeFrame` with `is_occluded()`; `ObjectUpdate` takes a frame; `uniform_frame()` |
| `examples/` | `webgpu_occlusion.rs`; `dump_wgsl` sections `occlusion_plane`, `occlusion_sphere` |
| `tests/` | `renderer_occlusion.rs` (GPU) |
| `tools/dump-webgpu.mjs` | a stray line from a merge (`pageFile`, undefined) made every dump throw; removed |

`docs/nodes.md` §39 is the long form.

The two materials' WGSL matches three's `m00`–`m02` structurally. The only
differences are the ones §8 already lists: `nodeVar` against `nodeConst`,
declaration order, and uniform numbering.

**In the browser** (the web gate, Chrome on SwiftShader) the page passes at 0
pixels but records no queries. wgpu 30's WebGPU backend drops the pass's
`occlusion_query_set`, and Chrome then rejects the whole frame, so
`occlusion::supported()` turns the queries off on that backend and the plane
stays blue (§39).

## Why not `webgpu_reversed_depth_buffer`

It was the first page asked for, and three.js itself fails its own reference
for it on this machine. It has been ported since, without a grade: see
`docs/webgpu_reversed_depth_buffer-progress.md`.
