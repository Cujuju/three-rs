//! Images, textures and materials.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use super::tree::{error, File, Id, Node, Property, Value};
use super::{unsupported, FbxLoader};
use crate::error::Error;
use crate::loaders::gltf_loader::decode_base64;
use crate::loaders::{TextureLoader, TgaLoader};
use crate::materials::{MaterialKind, MeshBasicNodeMaterial};
use crate::math::{Color, ColorSpace};
use crate::textures::{Texture, Wrapping};

const TGA: &str = "image/tga";

pub(super) type Materials = HashMap<Id, MeshBasicNodeMaterial>;

/// An entry of `images`.
enum Image<'a> {
    /// The name of a file next to the model.
    File(&'a str),
    /// One stored in it.
    Embedded(Rc<Embedded>),
    /// One stored in it that three has no type for.
    Unknown,
}

struct Embedded {
    /// From the extension of the image's name.
    mime_type: &'static str,
    bytes: Vec<u8>,
}

impl Image<'_> {
    fn load(&self, loader: &FbxLoader, directory: &Path) -> Result<Texture, Error> {
        match self {
            // Names start with a slash on some systems, and are relative here.
            Self::File(name) => {
                let path = directory.join(name.trim_start_matches('/'));
                loader.settings.manager.load_texture(&path)
            }
            Self::Embedded(image) if image.mime_type == TGA => {
                TgaLoader::new().texture(&image.bytes)
            }
            Self::Embedded(image) => {
                TextureLoader::new().from_bytes(&image.bytes, Some(image.mime_type))
            }
            Self::Unknown => Ok(placeholder()),
        }
    }
}

/// `new Texture()`, for a texture without an image.
fn placeholder() -> Texture {
    Texture::new(1, 1, None)
}

/// A string field that is neither absent nor empty.
fn text<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    node.text(key).filter(|text| !text.is_empty())
}

/// `parseImages()`. A video without a name is left out, where three throws.
fn images(file: &File) -> Result<HashMap<Id, Image<'_>>, Error> {
    let mut names = Vec::new();
    // By name: any video of an image finds it in the one that has it.
    let mut embedded = HashMap::new();
    for (id, node) in file.class("Video") {
        let name = text(node, "RelativeFilename").or_else(|| text(node, "Filename"));
        let Some(name) = name else { continue };
        names.push((id, name));
        let bytes = match node.get("Content") {
            Some(Value::Bytes(bytes)) if !bytes.is_empty() => bytes.clone(),
            Some(Value::Text(base64)) if !base64.is_empty() => decode_base64(base64)?,
            _ => continue,
        };
        let image = mime_type(name).map(|mime_type| Rc::new(Embedded { mime_type, bytes }));
        embedded.insert(name, image);
    }
    let images = names.into_iter().map(|(id, name)| {
        let image = match embedded.get(name) {
            Some(Some(image)) => Image::Embedded(image.clone()),
            Some(None) => Image::Unknown,
            None => Image::File(name.rsplit('\\').next().unwrap_or(name)),
        };
        (id, image)
    });
    Ok(images.collect())
}

/// The type `parseImage( videoNode )` gives an embedded image.
fn mime_type(name: &str) -> Option<&'static str> {
    let extension = name[name.rfind('.').map_or(0, |dot| dot + 1)..].to_lowercase();
    Some(match &*extension {
        "bmp" => "image/bmp",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "tif" => "image/tiff",
        "tga" => TGA,
        "webp" => "image/webp",
        _ => return None,
    })
}

/// `parseTextures( images )`.
fn textures(
    file: &File,
    loader: &FbxLoader,
    directory: &Path,
) -> Result<HashMap<Id, Texture>, Error> {
    let images = images(file)?;
    let mut textures = HashMap::new();
    for (id, node) in file.class("Texture") {
        let child = file.connections.of(id)?.children.first();
        let texture = match child.and_then(|child| images.get(&child.0)) {
            Some(image) => image.load(loader, directory)?,
            None => placeholder(),
        };
        let wrapping = |key: &str| match node.property(key).map_or(0.0, Property::number) {
            0.0 => Wrapping::Repeat,
            _ => Wrapping::ClampToEdge,
        };
        texture.set_wrapping(wrapping("WrapModeU"), wrapping("WrapModeV"));
        if let Some(scaling) = node.property("Scaling") {
            let [x, y, _] = scaling.vector()?;
            texture.set_repeat(x, y);
        }
        if let Some(translation) = node.property("Translation") {
            let [x, y, _] = translation.vector()?;
            texture.set_offset(x, y);
        }
        textures.insert(id, texture);
    }
    Ok(textures)
}

/// `parseMaterials( textureMap )`.
pub(super) fn parse(file: &File, loader: &FbxLoader, directory: &Path) -> Result<Materials, Error> {
    let textures = textures(file, loader, directory)?;
    let mut materials = HashMap::new();
    for (id, node) in file.class("Material") {
        // Materials nothing is connected to are not used.
        if file.connections.get(id).is_some() {
            materials.insert(id, material(file, id, node, &textures)?);
        }
    }
    Ok(materials)
}

/// The first of two properties the node has, the second only if it is a color.
fn color(node: &Node, key: &str, or: &str, kinds: &[&str]) -> Result<Option<Color>, Error> {
    let alternative = || {
        let property = node.property(or);
        property.filter(|property| kinds.contains(&&*property.kind))
    };
    let Some(property) = node.property(key).or_else(alternative) else {
        return Ok(None);
    };
    let [r, g, b] = property.vector()?;
    let mut color = Color::default();
    color.set_rgb(r, g, b, ColorSpace::Srgb);
    Ok(Some(color))
}

/// `parseMaterial( materialNode, textureMap )`.
fn material(
    file: &File,
    id: Id,
    node: &Node,
    textures: &HashMap<Id, Texture>,
) -> Result<MeshBasicNodeMaterial, Error> {
    let shading_model = match node.get("ShadingModel") {
        Some(Value::Text(text)) => Some(text),
        Some(Value::Property(property)) => match &property.value {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        },
        _ => None,
    };
    let shading_model = shading_model.ok_or_else(|| error("A material has no ShadingModel"))?;
    let white = Color::new(1.0, 1.0, 1.0);
    let mut material = match &*shading_model.to_lowercase() {
        "lambert" => MeshBasicNodeMaterial::lambert(white),
        _ => MeshBasicNodeMaterial::phong(white),
    };
    set_parameters(&mut material, node)?;
    for (child, relationship) in &file.connections.of(id)?.children {
        let relationship = relationship.as_deref().unwrap_or("undefined");
        let texture = texture(file, textures, *child)?;
        set_map(&mut material, relationship, texture)?;
    }
    Ok(material)
}

/// `parseParameters()`, up to the textures.
fn set_parameters(material: &mut MeshBasicNodeMaterial, node: &Node) -> Result<(), Error> {
    const COLORS: &[&str] = &["Color", "ColorRGB"];
    let number = |key: &str| node.property(key).map(Property::number);
    let parsed = |key: &str| node.property(key).map(Property::parse_float);
    if let Some(scale) = number("BumpFactor") {
        material.bump_scale = scale;
    }
    if let Some(scale) = number("DisplacementFactor") {
        material.displacement_scale = scale;
    }
    if let Some(color) = color(node, "Diffuse", "DiffuseColor", COLORS)? {
        material.color = color;
    }
    if let Some(color) = color(node, "Emissive", "EmissiveColor", COLORS)? {
        material.emissive = color;
    }
    if let Some(intensity) = parsed("EmissiveFactor") {
        material.emissive_intensity = intensity;
    }
    // After Blender: a factor of 0 or 1 says nothing about transparency.
    let mut opacity = 1.0 - parsed("TransparencyFactor").unwrap_or(0.0);
    if opacity == 1.0 || opacity == 0.0 {
        opacity = parsed("Opacity").unwrap_or(1.0);
    }
    material.opacity = opacity;
    if opacity < 1.0 {
        material.transparent = true;
    }
    if let Some(reflectivity) = number("ReflectionFactor") {
        material.reflectivity = reflectivity;
    }
    // `setValues()` skips what a `MeshLambertMaterial` does not have.
    if material.kind == MaterialKind::Phong {
        if let Some(shininess) = number("Shininess") {
            material.shininess = shininess;
        }
        if let Some(color) = color(node, "Specular", "SpecularColor", &["Color"])? {
            material.specular = color;
        }
    }
    Ok(())
}

/// `getTexture( textureMap, id )`.
fn texture(
    file: &File,
    textures: &HashMap<Id, Texture>,
    mut id: Id,
) -> Result<Option<Texture>, Error> {
    if file.object("LayeredTexture", id).is_some() {
        // Three discards all layers but the first.
        let first = file.connections.of(id)?.children.first();
        id = first
            .ok_or_else(|| error("A layered texture has no layers"))?
            .0;
    }
    Ok(textures.get(&id).cloned())
}

fn set_map(
    material: &mut MeshBasicNodeMaterial,
    relationship: &str,
    texture: Option<Texture>,
) -> Result<(), Error> {
    let srgb = |texture: Option<Texture>| {
        if let Some(texture) = &texture {
            texture.set_color_space(ColorSpace::Srgb);
        }
        texture
    };
    match relationship {
        "Bump" => material.bump_map = texture,
        "DisplacementColor" => material.displacement_map = texture,
        "Maya|TEX_ao_map" => material.ao_map = texture,
        "DiffuseColor" | "Maya|TEX_color_map" => material.map = srgb(texture),
        "EmissiveColor" => material.emissive_map = srgb(texture),
        "NormalMap" | "Maya|TEX_normal_map" => material.normal_map = texture,
        "SpecularColor" => material.specular_map = srgb(texture),
        "TransparentColor" | "TransparencyFactor" => {
            material.alpha_map = texture;
            material.transparent = true;
        }
        "ReflectionColor" => return Err(unsupported("material texture ReflectionColor")),
        // What three has no map for.
        _ => {}
    }
    Ok(())
}
