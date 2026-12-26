# webgpu_postprocessing_motion_blur

Branch `velocity-traa`, issue #163.

**Green at 1 pixel of 100000** at r188 (limit 0.1%), 9 draw calls, 102473
triangles.

## What the score says, and what it does not

The rung proves the page **builds and composes**. It does not prove that
anything is blurred.

Only the first frame is graded. On that frame `VelocityNode` has never seen
any object or camera, so it seeds every previous matrix with the current one,
as three's does. The velocity attachment is zero everywhere. `motion_blur`
then averages sixteen taps of the same texel, and the vignette darkens the
corners. So the score checks these things:

- the scene pass with `mrt( { output, velocity } )` builds;
- its second attachment is created and sampled;
- the skinned Xbot compiles with `positionPrevious` skinned by a second bone
  buffer;
- the two morphing boxes compile with `positionPrevious` morphed by a second
  influence buffer, and are drawn at their influences;
- the velocity attachment is `RGFormat` (`Rg16Float`);
- the blur loop and vignette are the page's;
- the scene under them is right.

It says nothing about the motion itself. `tests/velocity_frames.rs` checks
that on the GPU, over several frames, against hand-computed NDC distances:

- a plane moved one unit;
- the camera moved one unit;
- a skinned plane whose only bone moved one unit, which proves that last
  frame's bones reach `positionPrevious`;
- an attached skinned plane moved one unit, which needs last frame's
  `bindMatrixInverse`;
- a morphed plane whose influence changed, which proves the same of last
  frame's influences;
- two cameras drawing one scene per frame, each with its own history;
- `set_velocity_projection_matrix()` hiding a view-offset jitter.

Each case also checks a zero on the first frame and on a frame after the
motion stops. The page's output quad is checked against three's dump
(`m14`) by `motion_blur_matches_three` in `tests/nodes_display_wgsl.rs`, and
the morphing boxes' vertex stage against `m09` by
`previous_morph_matches_three`.

## What this rung adds

| area | what |
|---|---|
| `src/nodes/velocity.rs` | `velocity`, and `VelocityState`, the previous-frame store: per camera and object, per skeleton, and per mesh for the bind matrix and the morph influences |
| `src/nodes/frame.rs` | `NodeFrameState.velocity`, swept with the other per-frame maps |
| `src/nodes/node.rs` | `UniformSource::{PreviousModelWorldMatrix, VelocityProjectionMatrix, PreviousProjectionMatrix, PreviousCameraViewMatrix}`, `BufferSource::PreviousBoneMatrices`; with r188, `UniformSource::{PreviousMorphBase, PreviousBindMatrixInverse}` and `BufferSource::PreviousMorphInfluences` |
| `src/nodes/morph.rs` | `positionPrevious` morphed with last frame's influences (`MorphEntry.previous`) |
| `src/nodes/tsl.rs` | `positionPrevious` |
| `src/nodes/skinning.rs` | `positionPrevious` skinned with last frame's bones when the MRT has `velocity` (`SkinEntry.previous`) |
| `src/nodes/builder.rs` | `NodeProgram.reads_velocity`, which gates every bit of the bookkeeping |
| `src/renderer/mod.rs` | the update step in `draw()`; the bone roll in `update_skeleton`; `set_velocity_projection_matrix()`; skinned shadow casters |
| `src/nodes/display/motion_blur.rs` | `MotionBlur.js` |
| `src/materials/node_material.rs` | the Phong-family hemisphere fix (below) |

## Two things the scene found

**Hemisphere lights under Phong were lost.** The page lights a Phong floor
and Phong walls with two `HemisphereLight`s and a sun. The port pushed each
hemisphere's `irradiance +=` during the direct-light loop. When the scene had
no `AmbientLight`, the tail then reset `irradiance` to zero, which wiped those
adds. The right wall came out nearly black. Three's order is: direct lights,
then the reset, then the hemisphere adds. `setup_phong` now follows it. This
fixes every Phong, Lambert and Toon material lit by a hemisphere light.

**Skinned shadow casters were drawn unskinned.** The Xbot casts the sun's
shadow. The shadow pass now runs `update_skeleton` and binds the bones as the
main pass does. Point-light shadows of skinned meshes are still unskinned.

## Divergences

- The history is keyed by object id and camera id in the renderer's
  `NodeFrameState`, not held in a `WeakMap` on the node (#154, decision 1).
  An object's or a skeleton's entry is held weakly and goes when the object
  is dropped, as a `WeakMap` entry would. A camera's entry, and the object
  matrices it holds, goes after `CACHE_GRACE_FRAMES` frames with no draw
  through it, where three's lives as long as the camera.
- `velocity.setProjectionMatrix( m )` is
  `Renderer::set_velocity_projection_matrix( Some( m ) )`, because the store
  belongs to the renderer.
- A frame ends at a render to the screen (`docs/nodes.md` §57.3), so a
  history rolls once per presented frame, as three's does once per `frameId`.
- The page sets the velocity texture's format after it makes the texture's
  node. Here a texture node takes its type from the format when it is made,
  so the example sets the format first.

## Left out

These are not on this page:

- `positionPrevious` for `InstancedMesh`, `BatchedMesh` and `Line2`;
- the bone-texture fallback for skeletons too large for a storage buffer;
- point-shadow skinning;
- morphed shadow casters (neither morphing box casts a shadow).

Three's per-object `useVelocity` mark is not ported either.
`ShadowBaseNode` sets it on a shadow caster drawn while the MRT has
`velocity`, so that the caster's shadow draw also builds the
`positionPrevious` path. Here a shadow draw never builds it. Nothing reads
velocity in a shadow map, so no pixel depends on it.
