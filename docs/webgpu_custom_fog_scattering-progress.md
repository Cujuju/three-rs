# `webgpu_custom_fog_scattering`

Status: **graded, passing.** 0 of 100000 pixels differ from three.js r188's own
`examples/screenshots/webgpu_custom_fog_scattering.jpg`, and three.js itself
differs by 0 on this machine. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu
on Vulkan. A frame is 16 draw calls and 938263 triangles.

Bare trees in exponential fog. A half-size gaussian blur of the scene is mixed
over it by the fog's own factor, so distant trunks smear and near ones do not.

| comparison | pixels |
| --- | --- |
| three.js r188 vs its reference JPEG | 0 of 100000 |
| this port vs the same JPEG | 0 of 100000 |
| this port vs three's frame here, 800×500, any difference | 0 of 400000 |

## What the page needed

- `generators/TreeGenerator.js` and its `createTreeMaterial()`, in
  `addons::generators`. `addons_generators` hashes the positions, normals and
  indices of the default tree and of the page's ten variants against what the
  JavaScript returns, and they are equal to the bit.

The `FirstPersonControls`, `gaussianBlur()` with a `resolutionScale` and the
density fog factor over a pass's `getViewZ` were already here.

## Where the example differs from the page

- `reference( 'density', 'float', scene.fog )` follows the object. A `FogExp2`
  is a plain value here, so `App::set_density` writes the scene's fog, the
  composite's uniform and the far plane together.
- The page's `outputNode` pulls the blur in when it is drawn. Here `animate`
  calls the blur's `render`, as in the other pages with a `GaussianBlurNode`,
  and leaves it out when scattering is off.

## Against the dump

`nodes_custom_fog_scattering_wgsl` compares what each stage computes over
`tests/fixtures/webgpu_custom_fog_scattering/`.

| three's module | gate |
| --- | --- |
| `m02`, `m03`, the instanced trees | every varying, the surface, the fog, the output |
| `m04`, `m05`, the ground | every varying, the diffuse colour, the fog |
| `m07`, `m08`, the blur | the output of both passes |
| `m09`, the composite | the output, sRGB included |

Two differences in the shared lighting code change no value. A hemisphere light
declares its colours and direction a second time for the specular, which the
gate checks by each uniform's source. An unlit material's colour is written
directly, where three adds it to zeros and multiplies it by one.

## What is left out

- The inspector's GUI. Its settings are methods and public fields on the
  example's `App`, and `custom_fog_scattering_settings_change_the_frame` drives
  them.
- The page has no web-gallery entry yet; it runs in the native viewer as
  `custom_fog_scattering`.
