# `webgpu_volume_fire`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. Steady frame 34 to 46 ms (debug).

A teapot burning in a 100 x 100 x 200 voxel fluid. Seven compute passes advance
velocity, pressure and dye by a fixed 1/120 s step, a `VolumeNodeMaterial`
marches the dye at half resolution on its own layer, a second box drawn only
into the transmitted shadow map shadows the floor, and the volumetric pass is
blurred, bloomed and added to the scene.

**What the rung grades is the first frame only.** The harness pins the clock to
0, so the fluid has run no step and nothing burns. The moving fire is checked
separately, below.

## Reconciling with the plans

There is no scout plan. The page follows `examples/webgpu_volume_fire.html` at
r188, with three's WGSL dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_volume_fire/` (uncommitted). Three's own frame on this
machine is 0 pixels of 100000 off its reference. The example starts from Kam's
port in pull request #367, with these taken back to what the page does:

- its volume shading used `discard_if( c )` where the page has `c.discard()`.
  `discard_if` discards *unless* `c`; the page's form is
  `if_then( c, [ discard() ] )`.
- it chose between the two dye textures with a `read_b` uniform and a
  `select()` in every shader. The page rebinds a texture node, so its shaders
  sample one texture; see below.

## What was added

| area | what |
| --- | --- |
| `examples/` | `webgpu_volume_fire.rs` |
| `src/nodes/display/curl_noise.rs` | `curlNoise.js`: `snoise`, `snoise_vec3`, `curl_noise` |
| `src/bin/` | the viewer entry and its (empty) asset manifest |
| `tests/nodes_volume_wgsl.rs` | the curl-noise kernel, both volume fragments, the teapot and the floor, against three's dumped WGSL |

`VolumeNodeMaterial`, a light's `colorNode` and the transmitted shadow's use of
them landed one commit earlier, with `webgpu_volume_lighting`'s
`SpotLight.map`.

## The dye's two states

The page swaps `dyeTexNode.value` after every step. A texture node here holds
one texture for its life, so the example builds both states up front, two sets
of kernels and two pairs of materials, and switches the meshes between them.

The transmitted shadow samples the *current* dye too: three merges texture
nodes by the texture's `uuid`, so the swap reaches the shadow material's taps.

## What the WGSL found

The flows match after `docs/nodes.md` §8's renumbering, but for:

- the transmitted shadow is `.xyz` here and a `vec4` in three (§43);
- `textureStore`'s coordinate is wrapped in a second, redundant `vec3<u32>( )`;
- a volume material without a colour multiplies its alpha by a black
  `colorNode`'s, which is 1.

## What the pixels found

The first run panicked on an unrendered texture: `GaussianBlurNode` is not one
of the nodes the renderer updates by itself, so `animate()` renders it by hand,
as `webgpu_procedural_texture` does.

### The fire once it moves

Three's page was run in Chrome with the harness clock advanced by 1/30 s a
frame, and the port with the same clock. The two were compared by the same
`image.js`, and three was run twice to see how far it lands from itself:

| frame | port vs three | three vs three |
| --- | --- | --- |
| 1 to 5 | 0 pixels, mean 0.000 to 0.008 | not run |
| 30 | 1 pixel, mean 0.125 | 2 pixels, mean 0.092 |
| 121 | 2434 pixels, mean 2.361 | 3127 pixels, mean 2.475 |

three does not repeat its own plume, and by four seconds the port is no further
from three than three is from itself. The likely cause is the emission pass,
where two of the teapot's vertices can write one voxel in one dispatch. A rung
on a later frame would therefore fail for three as well. This was a by-hand run, one or two samples a row;
no test repeats it.

## Left out

- `DragControls`: there is no such addon here. The page's use of it, dragging
  the teapot in the camera's plane, is written in the example and has not been
  checked against three.
- `shadowSide`. The page sets `FrontSide` on a `BackSide` material, which is
  what the shadow pass picks here anyway.
- The `Inspector`'s sliders. `App::params` holds what they write.
