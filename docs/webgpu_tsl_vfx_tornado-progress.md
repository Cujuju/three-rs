# `webgpu_tsl_vfx_tornado`

Status: **ported, identical to three.js here, rung ignored.** Three.js r188's
own frame for this page scores 103 of 100000 pixels against its own
`examples/screenshots/webgpu_tsl_vfx_tornado.jpg` on this machine (Intel Iris
Xe, Mesa 25.3.6; three on Chrome's WebGPU, the port on wgpu and Vulkan), over
the limit of 0.1% that 100 already fails. The port scores the same 103, and
differs from three's frame, dumped with `tools/dump-webgpu.mjs`, in 0 of
400000 full-size pixels. So the e2e rung is `#[ignore]`d, as it is for the
other pages three itself fails here. A steady frame is 18 draw calls and
3215 triangles and builds nothing.

Two open `CylinderGeometry( 1, 1, 1, 20, 20, true )` share one
`twistedCylinder()` displacement, a parabola with a ripple up it; the inner is
emissive and the outer black. Under them is a plane with the same noise in
radial coordinates. All three replace `outputNode` with a `Fn` over two reads
of `rgb-256x256.png` at level 1. The scene goes through
`bloom( scenePassColor, 1, 0.1, 1 )`, which only the emissive colours, over 1,
get past.

## Following the page

`~/src/vendor/three.js/examples/webgpu_tsl_vfx_tornado.html`, statement for
statement. The WGSL of the three materials (`m02` to `m06`) is gated by
`tests/nodes_tornado_wgsl.rs` against three's text in
`tests/fixtures/webgpu_tsl_vfx_tornado/`. `tests/renderer_vfx_tornado.rs` runs
it at other times than the graded frame's 0 and edits its uniforms.

A page port of this example was first proposed by an outside contributor in PR
#367, against an earlier three.js; the time and uniform test follows the one
there.

The page needed nothing the port did not have.

## Not ported

- The Inspector GUI. The values it edits are `App::uniforms`.
