# `webgpu_postprocessing_ssgi`

Status: **ported, not graded.** three.js r188 scores 8843 of 100000 pixels
(8.8%) against its own `examples/screenshots/webgpu_postprocessing_ssgi.jpg`
here, over the 0.1% limit, and lists the page in `test/e2e/puppeteer.js`'
exceptions. The port scores the same 8843. The e2e test is `#[ignore]`d with
that reason, as `webgpu_postprocessing_ssr_mirror`'s is. Measured on an Intel
Iris Xe, Mesa 25.3.6, wgpu on Vulkan. A frame is 26 draw calls.

The example is the r188 page: a pre-pass, SSGI over the reprojected beauty of
the previous frame, a beauty pass that shades the result through
`builtinIndirectDiffuseContext()`, and TRAA.

## Against three's own frames

| comparison | first frame | second | twelfth |
| --- | --- | --- | --- |
| three.js r188 vs its reference JPEG | 8843 of 100000 | 2989 | 2 |
| this port vs the same JPEG | 8843 of 100000 | 2989 | 2 |
| this port vs three.js r188, any channel, any difference | 0 | 0 | 0 |

The images are compared at half size, as the e2e compares them. three's later
frames are `tools/dump-webgpu.mjs --html` on a copy of the page that asks for
that many frames before it reports itself done.

The screenshot is of a settled picture. The harness takes the first frame,
and SSGI gathers the *previous* frame's beauty, so that frame has the AO and
no bounced light. `webgpu_postprocessing_ssgi_settled` in
`tests/e2e/main.rs` compares the twelfth frame with the same screenshot at the
same 0.1%, and runs with the other rungs. It is a check, not the page's grade.

## What is checked

- **The shaders**, with three's r188 dumps of this page
  (`tests/nodes_display_wgsl.rs`), by the fingerprint the other display gates
  use: the multiset of calls and float literals, the if/else/for sequence, and
  the bindings.
  - `ssgi_matches_three` checks the SSGI quad's fragment body (fixture
    `webgpu_postprocessing_ssgi_m07_ssgi.wgsl`). It is the whole of three's
    `gi` function: two slices of horizon search, each with two
    `stepCount`-long marches and the light gathering, after the
    `useTemporalFiltering` rotations and offsets.
    `ssgi_spatial_offsets_matches_three` and
    `ssgi_gtao_fast_acos_matches_three` check its two helper functions.
  - `ssgi_shapes_match_three` checks what that fingerprint cannot see in
    the same body. `OutputType` has to be `m0 : f32` and `m1 : vec3<f32>`.
    The two `.yx` swizzles have to sit on the `clamp( … )` of the horizon
    angles, one in each branch of `if ( true )` / `if ( false )`. And the
    port's swizzle, operator and integer-literal multisets and its seventeen
    single-assignment if/else selects have to be three's. A swap of `.x`
    and `.y` inside one expression would still pass. A diff of the whole
    normalized text is not run: the port spills into `nodeVar`s what three
    inlines as `let nodeConst`s, and the two texts differ on about 400
    lines.
  - `ssgi_history_matches_three` checks the reprojected beauty's quad
    (`…_m06_rtt.wgsl`).
  - `ssgi_beauty_matches_three` checks the two statements of the beauty pass
    the context adds or changes (`…_m09_beauty.wgsl`): the context's
    `vec4( gi * PI, 1 - ao )`, and the `indirectDiffuse` it goes into.
  - `ssgi_traa_resolve_matches_three` checks the TRAA resolve
    (`…_m12_traa_resolve.wgsl`).
- **The page's frames.** `tests/ssgi_page_frames.rs`: red over green beside
  the red and green walls goes from 1.000 and 1.000 on the first frame to
  1.277 and 0.888 once settled. `Direct` drops the context and takes them back
  to 1.007 and 0.999; `Combined` restores them.
- **The frames.** `tests/ssgi_frames.rs` runs on the GPU. It renders an
  unlit red wall on an unlit white floor at 64×64, with two slices
  and eight steps, and checks:
  - the sky keeps its clear: white in the AO and black in the GI, since
    three's backend clears every attachment after the first to black;
  - the floor at the wall's foot is darker in the AO than the open floor
    (about 210 against 240 on the Iris Xe);
  - no AO pixel is black, so nothing is NaN;
  - the floor at the wall's foot gathers the wall's red as GI, red well
    above green, and more of it than the open floor (about 204 against 0);
  - with temporal filtering off two frames are identical, and with it on
    they differ;
  - `use_linear_thickness = 1` darkens the AO (about 480 pixels darker,
    none brighter): the thickness multiplier is 12 or more on this scene;
  - `use_screen_space_sampling = false` lets the open floor reach the wall
    (red about 69 against 0): the march gets about four times as long;
  - `backface_lighting = 1` only adds GI, and lights the open floor from
    its own backfacing samples (green about 62 against 0);
  - `set_resolution_scale( 0.5 )` halves both targets and still darkens the
    wall's foot and lights it red;
  - `gi_intensity = 0` is a uniform write that blacks the GI out on the
    next frame.

## What is left out

`docs/nodes.md` §69.3 lists what `ssgi()` lacks. The page's GUI is not ported:
its settings are public `SettableValue`s on `SsgiNode`, and its output views
are the example's `update_postprocessing()`.

The GI target is `RG11B10UFloat`, as in three. If the adapter cannot render
to it, the port logs three's error and the effect fails, as three's does:
wgpu rejects the attachment as a validation error. A wider format is no
fallback, because the shader writes a `vec3<f32>` and wgpu rejects a
four-channel target for it.

The page is not in the browser shell. The shell builds only the README's
graded examples, and the web gate grades every one it builds (see
`web/README.md`, "Adding an example").
