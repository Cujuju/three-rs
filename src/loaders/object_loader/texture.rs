use super::{array, boolean, integer, invalid, list, number, string};
use crate::loaders::loader::{finish_all, LoaderBase, Request};
use crate::math::ColorSpace;
use crate::nodes::TextureSource;
use crate::textures::{MinFilter, Texture, TextureFilter, Wrapping};
use crate::Error;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

// r187 constants.js, DataTexture defaults.
const UV_MAPPING: u32 = 300;
const RGBA_FORMAT: u32 = 1023;
const UNSIGNED_BYTE: u32 = 1009;
const NEAREST_FILTER: u32 = 1003;
const LINEAR_FILTER: u32 = 1006;

/// Decode synchronously, then deliver manager callbacks in vendor order.
#[derive(Default)]
pub(super) struct Images {
    pending: Vec<(Request, bool)>,
}

impl Images {
    pub(super) fn failed(&self) -> bool {
        self.pending.iter().any(|(_, failed)| *failed)
    }

    pub(super) fn finish(self) {
        for (request, failed) in self.pending {
            request.end_scene_image(failed);
        }
    }

    fn load(&mut self, request: Request) -> Result<Texture, Error> {
        let result = request.scene_image();
        self.pending.push((request, result.is_err()));
        let image = Rc::unwrap_or_clone(result?);
        Ok(Texture::new(image.width, image.height, Some(image.data)))
    }
}

fn image_request(loader: &LoaderBase, directory: &Path, url: &str) -> Request {
    let absolute = url.starts_with("//")
        || url.split_once(':').is_some_and(|(scheme, _)| {
            !scheme.is_empty() && scheme.bytes().all(|c| c.is_ascii_alphabetic())
        });
    if absolute {
        loader.start(Path::new(url))
    } else {
        loader.start(&directory.join(url))
    }
}

fn inline_image(url: &Value) -> Result<Texture, Error> {
    if url["type"] != "Uint8Array" {
        return Err(invalid("image (expected URL or inline Uint8Array)"));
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
    Ok(Texture::data_rgba8(width, height, pixels))
}

pub(super) fn parse(
    json: &Value,
    base: &LoaderBase,
    directory: &Path,
    batch: &mut Images,
) -> Result<HashMap<String, TextureSource>, Error> {
    let directory = if base.resource_path.as_os_str().is_empty() {
        directory
    } else {
        &base.resource_path
    };
    let loader = LoaderBase::new(base.manager.clone());
    // Validate the catalog before starting any managed requests.
    let mut records = Vec::new();
    let mut urls = Vec::new();
    for image in list(json, "images")? {
        let uuid = string(image, "uuid")?;
        let inline = match image["url"].as_str() {
            Some("") => return Err(invalid("empty image URL")),
            Some(url) => {
                urls.push(url);
                None
            }
            None => Some(inline_image(&image["url"])?),
        };
        records.push((uuid, inline));
    }
    let requests = urls
        .into_iter()
        .map(|url| image_request(&loader, directory, url))
        .collect();
    let mut external = finish_all(requests, |request| batch.load(request))?.into_iter();
    let mut images = HashMap::new();
    for (uuid, inline) in records {
        let source = inline
            .or_else(|| external.next())
            .ok_or_else(|| invalid("image URL"))?;
        images.insert(uuid, source);
    }

    // Move the original pixels into the last texture using each source.
    let definitions = list(json, "textures")?;
    let mut last_use = HashMap::new();
    for (index, d) in definitions.iter().enumerate() {
        last_use.insert(string(d, "image")?, index);
    }
    let mut textures = HashMap::new();
    for (index, d) in definitions.iter().enumerate() {
        let image = string(d, "image")?;
        let texture = if last_use[image] == index {
            images.remove(image)
        } else {
            images.get(image).map(Texture::clone_texture)
        }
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
    if d.get("flipY").is_some() {
        t.set_flip_y(boolean(d, "flipY", false)?);
    }
    if d.get("generateMipmaps").is_some() {
        t.set_generate_mipmaps(boolean(d, "generateMipmaps", false)?);
    }
    t.set_mipmaps_auto_update(boolean(d, "mipmapsAutoUpdate", true)?);
    if boolean(d, "premultiplyAlpha", false)?
        || !matches!(integer(d, "unpackAlignment", 1)?, 1 | 2 | 4)
    {
        return Err(invalid("texture upload settings"));
    }
    t.set_anisotropy(
        integer(d, "anisotropy", 1)?
            .try_into()
            .map_err(|_| invalid("anisotropy"))?,
    );
    if d.get("magFilter").is_some() {
        t.set_mag_filter(match integer(d, "magFilter", NEAREST_FILTER)? {
            NEAREST_FILTER => TextureFilter::Nearest,
            LINEAR_FILTER => TextureFilter::Linear,
            _ => return Err(invalid("magFilter")),
        });
    }
    if d.get("minFilter").is_some() {
        t.set_min_filter(match integer(d, "minFilter", NEAREST_FILTER)? {
            NEAREST_FILTER => MinFilter::Nearest,
            1004 => MinFilter::NearestMipmapNearest,
            1005 => MinFilter::NearestMipmapLinear,
            LINEAR_FILTER => MinFilter::Linear,
            1007 => MinFilter::LinearMipmapNearest,
            1008 => MinFilter::LinearMipmapLinear,
            _ => return Err(invalid("minFilter")),
        });
    }
    t.set_needs_update();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loaders::ObjectLoader;

    #[test]
    fn content_is_shared_by_image_uuid_only() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../tests/fixtures/loaders/object.json"))
                .unwrap();
        let mut scene = fixture["resources"].clone();
        scene["object"] = serde_json::json!({"type":"Group","uuid":"root"});
        scene["images"][0]["url"] = scene["images"][1]["url"].clone();
        let loaded = ObjectLoader::new().parse(&scene).unwrap();
        let content = |id: &str| {
            let TextureSource::Texture2D(texture) = &loaded.textures[id] else {
                panic!("expected 2D")
            };
            texture.borrow().content_id
        };
        assert_eq!(content("first"), content("second"));
        assert_ne!(content("first"), content("third"));
    }
}
