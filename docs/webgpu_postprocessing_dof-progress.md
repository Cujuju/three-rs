# webgpu_postprocessing_dof

Status: **green at 0 of 100000 pixels** against three.js r188's own
`test/e2e/image.js`. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. three's own
frame here (`node tools/dump-webgpu.mjs webgpu_postprocessing_dof`) also scores
0. At 800x500 the two frames differ by at most 1 of 255 in any channel, on
50179 of 400000 pixels.

The page was not graded before r188: three listed it in its e2e exception list
(`test/e2e/puppeteer.js`, under "Black screen") until afd453f49e took it off.
Neither the page's source nor its reference changed between 5f610f5 and r188.

## What is checked

- **The page.** The `webgpu_postprocessing_dof` rung of `tests/e2e/main.rs`
  grades the first frame. `steady_frame_builds_nothing` checks that the frames
  after it create no GPU objects.
- **Every shader the node draws.** `DepthOfFieldNode`'s nine draws use
  seven distinct quad shaders (blur64 and blur16 each serve both fields).
  `tests/nodes_display_wgsl.rs` compares all seven with three's dump of this
  page (`node tools/dump-webgpu.mjs webgpu_postprocessing_dof`), with the
  same fingerprint as the other display gates: calls, float literals,
  control flow and bindings. The seven fixtures are
  `webgpu_postprocessing_dof_m*.wgsl`, copied verbatim from the dump.

  | dump | quad | test |
  |---|---|---|
  | `m04` | the CoC, written to two red attachments through `outputStruct( near, far )` | `dof_coc_matches_three` |
  | `m05` | the near field's horizontal Gaussian: `float` taps of the near CoC, merged in pairs | `dof_coc_gaussian_horizontal_matches_three` |
  | `m06` | the vertical Gaussian: `vec4` taps of the horizontal pass's RGBA target, direction `( 0, 1 )` | `dof_coc_gaussian_vertical_matches_three` |
  | `m07` | the blurred near CoC into the half-resolution target | `dof_coc_blurred_matches_three` |
  | `m08` | `blur64`, the 64-tap Vogel gather | `dof_blur64_matches_three` |
  | `m09` | `blur16`, the 16-tap max filter | `dof_blur16_matches_three` |
  | `m10` | the composite | `dof_composite_matches_three` |

  The fingerprint does not see member types, swizzles or constructors, so
  two string checks sit beside it: `dof_coc_writes_two_f32_members` (the
  CoC's `OutputType` has two `f32` members, assigned the `.x` and `.y` of
  the one `vec2` its `Fn` returns, and no quad swizzles a scalar read twice) and `dof_composite_builds_its_vec4`
  (the composite's `vec4( 0, 0, 0, 1 )` and its two `.xyz` mixes).
- **The kernels.** A unit test checks that `generate_kernels()` splits the
  80 Vogel points into 16 and 64, every fifth point to the small kernel, as
  three's loop does.
- **The cost.** 11 draw calls and 635050 triangles a frame: the instanced
  spheres, the node's nine quads and the output. The page also runs in the
  native viewer (`viewer postprocessing_dof`).

## What is left out

- **The inspector GUI** (focus distance, focal length, bokeh scale). The
  uniforms keep their defaults: 500, 200 and 10.
- **`CubeTextureLoader`'s asynchrony.** The six faces are decoded before the
  first frame.

The node's own divergences are in `docs/nodes.md` §66 and in the
`depth_of_field.rs` module docs.
