# `webgpu_postprocessing`

Status: **green at 97 of 100000 pixels** (limit 100) against three.js r188's
own `test/e2e/image.js`. Intel Iris Xe, Mesa 25.3.6, wgpu on Vulkan. Three
itself scores the same 97 on this machine: the port's 800×500 frame is
byte-identical to three's `actual_full.png` (maximum channel difference 0).

At 5f610f5 both scored 107, over the limit, and the e2e test was `#[ignore]`d.
three.js b5420afe57 changed the page's random sequence and regenerated the
reference, and the new layout falls three pixels inside the limit. It is not
registered in the viewer, the web shell or the README's graded table.

One hundred flat-shaded Phong spheres in fog, spun by the page's `animate`,
through `rgbShift( rtt( dotScreen( scenePass ) ) )`. The scene takes the first
800 `Math.random()` draws; the page's `new Inspector()` makes none since
three.js b5420afe57 (five at 5f610f5).

## Reconciling with the plans

This page was dropped once before for "sitting on the 0.1% line". It still
sits there, with a known cause now. `dot_screen` and `rgb_shift` were already
ported and gated against this page's `m03` and `m05`
(`tests/nodes_display_wgsl.rs`). The rung adds only the example and the e2e
test. Porting it also fixed `tools/dump-webgpu.mjs`, which threw a
`ReferenceError` on a stale `pageFile` line before it could dump any page.

## Where the pixels are (5f610f5)

They are isolated one- and two-pixel spots on the rims of halftone dots,
scattered across the whole frame (for example (274,10), (268,15) and
(226,245) in the 400×250 graded image), not a region or an object. The dot
screen multiplies the channel average by 10 before it adds the dot pattern,
so a difference of one LSB between the GPU that made the reference and this
one moves a dot's rim by a pixel. Three in Chrome and the port agree to the
bit on this Iris Xe, and both disagree with the reference by the same 107.

Nothing in the port can close that without fitting to the JPEG, which the
rules forbid. The r188 reference has the same sensitivity, so the page can
fail by a few pixels on another GPU without the port being wrong.
