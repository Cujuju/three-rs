# `webgpu_sky`

Status: **green.** 0 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, threshold 0.1%. Intel Iris Xe, Mesa 25.3.6, wgpu on
Vulkan. 3 draw calls, 3981 triangles.

A `SkyMesh` scaled to 450 000 is the whole background: the Preetham daylight
model, the sun disc, and a cloud slab that reads gradient noise from a
mipmapped 512² texture baked on the first draw. A sphere of radius 400 at the
origin reflects it. A `CubeCamera` at the origin renders the scene into a 256²
half-float `CubeRenderTarget` every frame, with the sphere hidden. The
sphere's `MeshBasicNodeMaterial( { envMap } )` samples that cube along the
reflected view vector. ACES Filmic at exposure 0.05 (the GUI's default)
applies to the canvas pass only. The page opens on its Earth preset with the
sun at elevation 3° and azimuth -150°. Time is pinned to 0, so the clouds have
neither drifted nor evolved.

## Reconciling with the plans

There is no scout plan. The rung follows `examples/webgpu_sky.html` and
`examples/jsm/objects/SkyMesh.js` at r188, and three's WGSL was dumped by
`tools/dump-webgpu.mjs` into `target/dumps/webgpu_sky/` (uncommitted). The
sky's two stages (`m03`, `m04`) and the noise quad's fragment (`m01`) are
committed verbatim as `tests/fixtures/webgpu_sky/` and gated by
`tests/nodes_sky_wgsl.rs`. The sphere's material and the output pass are ones
every envmap rung already covers.

## What was added

| area | what |
| --- | --- |
| `src/addons/objects/` | `SkyNode` and `SkyMesh`: the seventeen uniforms as `SettableValue`s, the baked noise, `vertexNode` and `colorNode` |
| `src/cameras/cube_camera.rs` | `CubeCamera::new( near, far, renderTarget )` and `update( renderer, scene )` |
| `src/renderer/` | `CubeRenderTarget`; `RenderTarget::set_generate_mipmaps()` and the chain rebuilt after each render |
| `src/nodes/display/rtt.rs` | `RttOptions`, `autoUpdate` / `textureNeedsUpdate`, `sample_level()` |
| `src/nodes/` | the `CameraPixelAngle` and `CameraDirection` uniforms |
| `examples/` | `webgpu_sky.rs`; the `dump_wgsl` sections `sky` and `sky_noise` |
| `tests/` | `nodes_sky_wgsl.rs`; the mip chain in `renderer_half_float_target.rs` |

`docs/nodes.md` §59 is the long form.

## What the pixels found

Nothing to chase: the first graded r188 frame was 0 pixels off, after the
fixture test matched three's flow statement for statement.

## What is not ported

- `renderer.inspector` and its parameters panel draw nothing into the canvas.
  `EffectController`, `apply_preset()` and `gui_changed()` hold the GUI's
  values and callbacks, so a host can drive them. No rung renders the Mars and
  Titan presets.
- `CubeCamera.activeMipmapLevel` is not ported. The page renders mip 0 only.
