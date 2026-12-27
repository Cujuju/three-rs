# `webgpu_materials_retroreflection`

Status: **green.** 0 of 100000 pixels against r188's screenshot, threshold
0.1%. three.js itself scores 0 on this machine, and the port's full-size frame
equals three's own in every pixel. Intel Xe, wgpu on Vulkan.

Five traffic cones on wet asphalt at night. Their bands send the light of a
lamp on the camera back to it:

```js
bandMaterial.retroreflectivity = 1;
```

## What was added

| area | what |
| --- | --- |
| `src/materials/physical.rs`, `environment.rs`, `node_material.rs` | `retroreflectivity`, `retroreflectivityNode` and their lobe, `docs/nodes.md` §104 |
| `src/nodes/tsl.rs` | `retroreflectivity`, `material_retroreflectivity()` |
| `src/loaders/object_loader.rs` | `retroreflectivity` in a material's JSON |
| `src/nodes/reflector_node.rs` | a reflector that only a `hashBlur()` closure holds is kept, §104.1 |

## Divergences

* A mesh owns its material here, so the cones' shared materials are clones.
* The panel is not ported. `App` holds the lamp, the bands and the bloom, which
  are what it changes.

## Checked

`tests/nodes_display_wgsl.rs` compares the bands' whole fragment `main()` with
three's dump: calls, constants, control flow and bindings.

## Frames

Frames 2 and 3 build and upload nothing.
