# `webgpu_materials_envmaps_groundprojected`

Status: **green.** 3 of 100000 pixels against three.js r188's own
`test/e2e/image.js`, limit 100 (0.1%). Three itself scores the same 3 against
its reference here. Measured on an Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan.
A steady frame is 54 draw calls and 364571 triangles, 17 ms in a debug build.

A car lit by the PMREM of a sunrise HDR, on a skybox made of the same HDR
whose lower half `getGroundProjectedNormal()` lays on the ground.

The first version of this port is Kam's, from #367. The projection follows
r188's graph statement for statement now, the cube it samples has its mip
chain, and the page's `Grounded` switch turns to the HDR itself.

## Against three's own frame

At 800×500, no pixel differs.

## What the page needed

- **`getGroundProjectedNormal()`**, from `examples/jsm/tsl/utils/GroundedSkybox.js`,
  as `addons::grounded_skybox`.
- **Mipmaps in `fromEquirectangularTexture()`.** It sets
  `generateMipmaps = true` on the cube whatever the source has, and a
  `LinearFilter` still picks a level where the ground recedes. Without the
  chain 81247 of the 400000 pixels differ from three's frame, by 57 of 255 at
  most. The grader does not see it: that frame passes too.

## What is gated

| what | where |
| --- | --- |
| the skybox's WGSL, line for line | `tests/nodes_cubemap_wgsl.rs` |
| a converted cube has a full mip chain | `tests/background_blur.rs` |
| the frame | `webgpu_materials_envmaps_groundprojected` in `tests/e2e/main.rs` |
| no build or upload from the second frame on | the steady-frame strip of `tests/e2e/main.rs` |

`Grounded` off is not graded.

## Divergences

- **The car is there from the first frame.** The page adds it from the
  loader's callback; it is last in the scene either way.
- **The GUI is not ported.** `set_grounded` is what its checkbox does.
- **`toneMapped: false`** on the shadow plane has no counterpart. Nothing in
  r188's `WebGPURenderer` reads it.
