use super::{array, boolean, integer, invalid, list, number, string};
use crate::math::ColorSpace;
use crate::nodes::TextureSource;
use crate::textures::{MinFilter, Texture, TextureFilter, Wrapping};
use crate::Error;
use serde_json::Value;
use std::collections::HashMap;

// r187 constants.js, DataTexture defaults.
const UV_MAPPING: u32 = 300;
const RGBA_FORMAT: u32 = 1023;
const UNSIGNED_BYTE: u32 = 1009;
const NEAREST_FILTER: u32 = 1003;
const LINEAR_FILTER: u32 = 1006;

pub(super) fn parse(json: &Value) -> Result<HashMap<String, TextureSource>, Error> {
    let mut images = HashMap::new();
    for image in list(json, "images")? {
        let url = &image["url"];
        if url["type"] != "Uint8Array" {
            return Err(invalid("image (expected inline Uint8Array)"));
        }
        let width = integer(url, "width", 0)?;
        let height = integer(url, "height", 0)?;
        let bytes = list(url, "data")?;
        let size = width.checked_mul(height).and_then(|n| n.checked_mul(4));
        if bytes.is_empty() || size.map(|n| n as usize) != Some(bytes.len()) {
            return Err(invalid("RGBA image dimensions"));
        }
        let pixels = bytes
            .iter()
            .map(|v| {
                v.as_u64()
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or_else(|| invalid("image byte"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        images.insert(string(image, "uuid")?, (width, height, pixels));
    }
    let mut textures = HashMap::new();
    for d in list(json, "textures")? {
        let (width, height, pixels) = images
            .get(string(d, "image")?)
            .ok_or_else(|| invalid("image reference"))?;
        if integer(d, "format", RGBA_FORMAT)? != RGBA_FORMAT
            || integer(d, "type", UNSIGNED_BYTE)? != UNSIGNED_BYTE
            || integer(d, "mapping", UV_MAPPING)? != UV_MAPPING
            || !d["internalFormat"].is_null()
            || !d["compareFunction"].is_null()
            || boolean(d, "normalized", false)?
        {
            return Err(invalid("texture format or mapping"));
        }
        let texture = Texture::data_rgba8(*width, *height, pixels.clone());
        configure(&texture, d)?;
        textures.insert(
            string(d, "uuid")?.to_owned(),
            TextureSource::Texture2D(texture),
        );
    }
    Ok(textures)
}

fn wrapping(v: &Value) -> Result<Wrapping, Error> {
    match v.as_u64() {
        Some(1000) => Ok(Wrapping::Repeat),
        Some(1001) => Ok(Wrapping::ClampToEdge),
        Some(1002) => Ok(Wrapping::MirroredRepeat),
        _ => Err(invalid("wrap")),
    }
}

fn configure(t: &Texture, d: &Value) -> Result<(), Error> {
    t.set_color_space(match d.get("colorSpace").map(Value::as_str) {
        None | Some(Some("")) => ColorSpace::NoColorSpace,
        Some(Some("srgb")) => ColorSpace::Srgb,
        Some(Some("srgb-linear")) => ColorSpace::LinearSrgb,
        _ => return Err(invalid("colorSpace")),
    });
    if let Some(wrap) = d.get("wrap") {
        let [s, tv] = wrap
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| invalid("wrap"))?
        else {
            return Err(invalid("wrap"));
        };
        t.set_wrapping(wrapping(s)?, wrapping(tv)?);
    }
    for (key, set) in [
        ("offset", Texture::set_offset as fn(&Texture, f64, f64)),
        ("repeat", Texture::set_repeat),
        ("center", Texture::set_center),
    ] {
        if d.get(key).is_some() {
            let [x, y] = array(d, key)?;
            set(t, x, y);
        }
    }
    t.set_rotation(number(d, "rotation", 0.)?);
    // The renderer exposes only uv and uv1.
    let channel = integer(d, "channel", 0)?;
    if channel > 1 {
        return Err(invalid("texture channel"));
    }
    t.set_channel(channel as usize);
    t.set_flip_y(boolean(d, "flipY", false)?);
    t.set_generate_mipmaps(boolean(d, "generateMipmaps", false)?);
    t.set_mipmaps_auto_update(boolean(d, "mipmapsAutoUpdate", true)?);
    if boolean(d, "premultiplyAlpha", false)? || integer(d, "unpackAlignment", 1)? != 1 {
        return Err(invalid("texture upload settings"));
    }
    t.set_anisotropy(
        integer(d, "anisotropy", 1)?
            .try_into()
            .map_err(|_| invalid("anisotropy"))?,
    );
    t.set_mag_filter(match integer(d, "magFilter", NEAREST_FILTER)? {
        NEAREST_FILTER => TextureFilter::Nearest,
        LINEAR_FILTER => TextureFilter::Linear,
        _ => return Err(invalid("magFilter")),
    });
    t.set_min_filter(match integer(d, "minFilter", NEAREST_FILTER)? {
        NEAREST_FILTER => MinFilter::Nearest,
        1004 => MinFilter::NearestMipmapNearest,
        1005 => MinFilter::NearestMipmapLinear,
        LINEAR_FILTER => MinFilter::Linear,
        1007 => MinFilter::LinearMipmapNearest,
        1008 => MinFilter::LinearMipmapLinear,
        _ => return Err(invalid("minFilter")),
    });
    t.set_needs_update();
    Ok(())
}
