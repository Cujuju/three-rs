//! Port of `three.js/examples/jsm/tsl/math/Bayer.js`: `bayerDither` and
//! `bayer16`.
//!
//! They are a `tsl/math` addon, not a `tsl/display` one, but the first use
//! was as a display effect (`webgpu_postprocessing_retro` dithers before it
//! posterizes), so they live with them.

use crate::nodes::node::{Lazy, Type};
use crate::nodes::tsl::{float, int, mod_float, screen_size, screen_uv, texture_load, vec3_join};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::nodes::frame::{register_texture_update, NodeUpdate, NodeUpdateType};
use crate::nodes::NodeRef;
use crate::renderer::Renderer;
use crate::textures::Texture;

/// The page's `data:image/png;base64,…`, as the file it encodes.
const BAYER16_PNG: &[u8] = include_bytes!("bayer16.png");

/// `bayer16`'s texture and the `ImageBitmapLoader` that fills it.
struct Bayer16 {
    texture: Texture,
    /// The first frame that drew with the texture.
    first_frame: Cell<Option<u64>>,
    /// The decoded image, until the load is done.
    image: RefCell<Option<Vec<u8>>>,
}

impl NodeUpdate for Bayer16 {
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Frame
    }

    /// The loader's `onLoad`. Three starts the load while it builds the first
    /// material that uses the node, inside `renderer.render()`, and a promise
    /// cannot settle before that call returns.
    fn update_before(&self, renderer: &mut Renderer) -> bool {
        let frame = renderer.node_frame().frame_id;
        match self.first_frame.get() {
            None => self.first_frame.set(Some(frame)),
            Some(first) if first != frame => {
                if let Some(image) = self.image.take() {
                    self.texture.set_data(image);
                }
            }
            Some(_) => {}
        }
        true
    }
}

/// `bayer16( uv )` — a 16×16 Bayer matrix, repeated over the integer texels
/// of `uv` (a pixel coordinate, not a 0..1 one). A `vec4`; the pattern is
/// grey.
///
/// An alternative to blue noise: as
/// [`VolumeNodeMaterial::offset_node`](crate::materials::volume::VolumeNodeMaterial::offset_node)
/// it hides the banding of a march with few steps.
///
/// **It reads zero on the first frame that uses it**, as three's always does:
/// the matrix is a PNG that three only starts to decode while that frame
/// renders. The port's stand-in is zeros at the image's own size where three
/// binds a 1×1 texture, so the image arrives as an upload and rebuilds nothing.
pub fn bayer16(uv: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static BAYER16: Lazy<Rc<Bayer16>> = const { Lazy::new() }; }
    let bayer = BAYER16.with(|bayer| {
        bayer.get(|| {
            // The loader flips the bitmap (`imageOrientation: 'flipY'`) and
            // turns the texture's own `flipY` off; `Texture`'s default does
            // the same one flip.
            let image = crate::loaders::texture_loader::decode_png(
                std::path::Path::new("bayer16.png"),
                BAYER16_PNG,
            )
            .expect("three-rs: the embedded bayer16.png decodes");
            let zeros = vec![0; image.data.len()];
            let bayer = Rc::new(Bayer16 {
                texture: Texture::new(image.width, image.height, Some(zeros)),
                first_frame: Cell::new(None),
                image: RefCell::new(Some(image.data)),
            });
            register_texture_update(bayer.texture.id(), &bayer);
            bayer
        })
    });
    let texel = uv.into().to(Type::IVec2).modulo(int(16));
    texture_load(&bayer.texture, texel)
}

/// `bayerDither( color, steps = 32 )` — `color.rgb` plus a structured offset
/// in `[ -0.5, 0.5 ) / steps` from a 4×4 pattern over the screen's pixels,
/// to be quantised by [`posterize`](crate::nodes::tsl::posterize) with the
/// same `steps`:
///
/// `( mod( floor( x + 1 ) · floor( y + 1 ) · 17, 16 ) / 16 - 0.5 ) / steps`,
/// with `x` and `y` the pixel's coordinates `mod 4`.
///
/// Three's comment calls the pattern a "simplified Bayer matrix
/// approximation"; it is ported as written. A `vec3`.
pub fn bayer_dither(color: impl Into<NodeRef>, steps: impl Into<NodeRef>) -> NodeRef {
    let (color, steps) = (color.into(), steps.into());

    let screen_pos = screen_uv().mul(screen_size());
    let x = mod_float(screen_pos.x().floor(), float(4.0));
    let y = mod_float(screen_pos.y().floor(), float(4.0));

    // Simplified Bayer matrix approximation
    let bayer = mod_float(
        x.add(1.0).floor().mul(y.add(1.0).floor()).mul(17.0),
        float(16.0),
    )
    .div(16.0)
    .sub(0.5);

    // Apply dither offset before quantization
    let dither_offset = bayer.div(steps);

    vec3_join(vec![
        color.x().add(dither_offset.clone()),
        color.y().add(dither_offset.clone()),
        color.z().add(dither_offset),
    ])
}
