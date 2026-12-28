# `webgpu_materials_node_instance`

Status: **ported, not graded: three.js fails its own reference here.** 143 of
100000 pixels against three.js r188's own `test/e2e/image.js`, threshold 0.1%.
Three's own frame on this machine scores the same 143, and at the full 800x500
the port's frame is identical to it. The rung is `#[ignore]`d for that reason.
Intel Iris Xe, Mesa, wgpu on Vulkan.

1600 spheres on a wave, each with a colour and a phase of its own. By default
every material is a `NodeMaterialInstance` of one node material, whose graph
reads the two with `materialReference()`: the first frame builds the spheres'
program once. The page's other mode gives each sphere a node material, which is
1600 builds; that frame is identical to three's default one too.

## What was added

Three's WGSL was dumped by `tools/dump-webgpu.mjs` into
`target/dumps/webgpu_materials_node_instance/` (uncommitted). `m13` and `m14`
are the spheres, and the fixtures.

| area | what |
| --- | --- |
| `src/materials/node_material_instance.rs` | `NodeMaterialInstance` (`MeshBasicNodeMaterial::instance()`), `MaterialValue`, and r188's `NodeMaterialInstance.tests.js` |
| `src/materials/mod.rs` | the material's `properties` and `user_data`, the values a graph reads by name |
| `src/nodes/tsl.rs` | `material_reference()` |
| `src/renderer/mod.rs` | built programs are kept under the node material's id and version; uniforms stay under each instance's own |
| `examples/` | `webgpu_materials_node_instance.rs` |
| `src/bin/` | the viewer entry and its (empty) asset manifest |
| `tests/nodes_material_instance_wgsl.rs` | both stages against three's text, by what they compute |
| `tests/renderer_program_cache.rs` | instances share one program, draw their own values, and rebuild together |

## What the pixels found

The first frame had the right spheres in the wrong colours: 122398 pixels
differed. `Color.setHSL()` takes its values in the working colour space, linear
sRGB, unless told otherwise; the example had passed sRGB.

## What is not ported

- `materialReference()` without a `type`, with a `material`, or of an array or
  texture type. The type is given; a name the material lacks reads as zero.
- `materialReference()` in a full-screen quad's material. The port has no
  render object there, and panics with the message its other per-object
  uniforms give.
- Read-only node properties. A node field set on an instance is overwritten by
  its node material's when it is drawn, where three throws.
- Two instances with different textures are two builds. Three's key takes a
  texture's type; the port's built program names its textures.
- `compileAsync()` and the status line it feeds. The port builds at the first
  draw and counts in `renderer.info`.
- The inspector's GUI. `App::set_materials()` and `App::randomize_colors()` are
  its controls.
