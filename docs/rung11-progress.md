# Rung 11 — `webgpu_mesh_batch`

**Result at r188: 7 of 100000 pixels different, limit 0.1%.** The ladder is unmoved:
depth_texture 0 / instance_mesh 60 / materials_basic 0 / rtt 1 / lights_phong
31 / morphtargets 0 / shadowmap 7 / lights_physical 4 /
postprocessing_masking 18 / tsl_galaxy 40.

Under `WebGPURenderer` this page uses **no multi-draw, no indirect draws and no
storage buffers**. Three merges consecutive instances that draw the same range
(4c39d071ab): the 425 visible ones become 274 ordinary `drawIndexed()` calls in
one pass, against one pipeline and one bind group, varying only `(indexCount,
instanceCount, firstIndex, firstInstance)`. Everything per-instance lives in
three `DataTexture`s read with `textureLoad`. `renderer.info()` reports `calls
275` — the 274 merged draws plus the output-colour-transform quad.

The sections below are the original r186 log, where every instance was a draw of
its own and 453 were visible; what r188 changed is noted in place.

## The scout plan versus the tree (step 1)

The plan (2026-09-13) predates 0.2.0. The deltas:

| The plan says | The tree has |
|---|---|
| `Object3D` handles, `Mesh::new( geometry )` | `Node` newtype over `Rc<RefCell<Object3D>>`; `Mesh::new( geometry, material )`. `BatchedMesh::new()` returns a `Node` whose `Payload` is the batch, mirroring three.js' constructor. |
| "add an instanced-attribute upload path" | PR #90's instanced attribute cache already uploads one attribute per array. This rung needs none of it: `BatchedMesh` has no instanced attributes, only data textures. |
| "count the 453 draws by hand" | `renderer.info()` exists; `info.record_draw` is called per sub-draw, so the 453 land in `RenderCounts::calls`. |
| `Renderer::skip_random_draws` for the Inspector's five `Math.random()` draws | Kept in the example instead: this rung has no `range()` fills, so the example owns a `DeterministicRandom`. At r188 the Inspector draws nothing (b5420afe57) and there is nothing to skip. `skip_random_draws` stays a rung-13 (`range()`) mechanism. |
| Per-instance visibility as a third texture | r186 has no visibility texture; visibility is a CPU flag that decides whether an instance reaches the draw list. |

## What was added

| Area | What | Where |
|---|---|---|
| Textures | `DataTexture` — CPU-owned `f32`/`u32` image, versioned, uploaded once and re-uploaded on `set_needs_update()` | `src/textures/data_texture.rs` |
| Objects | `BatchedMesh`: geometry ranges in one `BufferGeometry`, `add_geometry` / `set_geometry_at` / `add_instance` / `set_matrix_at` / `set_color_at`, the three textures, the per-instance frustum cull and the sorted draw list | `src/objects/batched_mesh.rs` |
| Objects | `Payload::BatchedMesh`, `SubDraw`, `BatchCamera`, `SortContext`, `MultiDrawItem`, `CustomSort` | `src/objects/{payload,batched_mesh}.rs` |
| Utils | `radix_sort()` — the addons' hybrid radix sort (`examples/jsm/utils/SortUtils.js`) and `to_uint32()` (JS `>>> 0`) | `src/utils/sort_utils.rs` |
| Nodes | `batch()` / `batch_color()` / `batch_indirect_index()` — `src/nodes/accessors/Batch.js` | `src/nodes/batch.rs` |
| Nodes | `SampleMode::LoadTexel`, `TextureKind::{FloatData2D, Uint2D}`, `Node::TextureSize`, `Node::VaryingProperty`, `tsl::{modulo, ivec2, texture_size, texture_load_texel, varying_property}` | `src/nodes/{node,builder,wgsl,tsl}.rs` |
| Materials | `material.output_node` and `MaterialFlow::output_node` — `NodeMaterial.setup()`'s custom-output branch | `src/materials/{mod,node_material}.rs` |
| Renderer | `Renderable::sub_draws`, `batch_draws()` (r188: `_updateDrawParameters()` per draw, shadow passes included, with an indirect table per call depth), data-texture upload and binding, per-sub-draw `record_draw` | `src/renderer/{mod,programs}.rs` |
| Testing | `Strip::assert_steady_uploading()` — a steady frame that legitimately uploads N textures | `src/testing/strip.rs` |

## What the pixels found

Nothing: the example was green on the first render. The work that would
otherwise have shown up as wrong pixels was found by comparing the port's state
against the scout's `dump.json` before any GPU run. Three state gates now live
in `tests/objects_batched_mesh.rs`, and all three were bit-exact against the
dump's `writeTexture` payloads:

* the matrices texture (48×48 `rgba32float`, 9216 floats) — identical;
* the colours texture (23×23 `rgba32float`) — identical, including the alpha of
  1 that `Color.toArray()` never writes;
* the indirect texture — all 453 entries in the same order.

### The order of the first frame

Up to r187 `BatchedMesh` measured the first frame's depths from the wrong
origin (`getBoundingSphereAt()` overwrote the scratch vector that held the
camera position), and the port reproduced it. 640846e1ef gave the camera
position a vector of its own; the port follows, and every frame sorts from the
camera.

## What was ruled out

* **Multi-draw / indirect draws.** `chromium-experimental-multi-draw-indirect`
  is in the adapter's feature list in the dump, but the pass contains only plain
  `drawIndexed()` commands. Nothing in the backend needed to change beyond a
  list of `SubDraw`s on the `Renderable`.
* **Storage buffers.** None in the dump; the bind group is one uniform buffer
  and three sampled textures.
* **A second pipeline.** The output colour transform pass was already ported.
* **`Renderer::skip_random_draws`.** See the delta table.
* **A new comparator or threshold.** Three's own, unmodified.

## What was left out

* `BatchedMesh`'s optimisation/compaction API (`optimize()`, `deleteGeometry()`,
  `deleteInstance()`, `setGeometryIdAt()`), its `BufferGeometry` growth path
  and `toJSON()`.
* `ArrayCamera` frustums.
* The default sorts (`sortOpaque` / `sortTransparent`), shadow-casting,
  wireframe and non-indexed batches are ported but on no rung: this example
  installs its own `sortFunction` and has no lights.
  `tests/objects_batched_mesh.rs` and `tests/renderer_batched_mesh.rs` cover
  them.
* `reversedDepth`, which r186 passes to `setFromProjectionMatrix()`, is false
  on this page. `webgpu_reversed_depth_buffer` is the one that sets it.
