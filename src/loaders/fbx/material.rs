//! Images, textures and materials.

use std::collections::HashMap;

use super::tree::{error, File, Id, Node, Property, Value};
use super::{FbxImage, FbxLoader};
use crate::error::Error;
use crate::loaders::gltf_loader::decode_base64;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace};
use crate::textures::{Texture, Wrapping};

pub(super) type Materials = HashMap<Id, MeshBasicNodeMaterial>;

/// An entry of `images`: the file's name, or what is in `Content`.
#[derive(Clone)]
enum Image {
    File(String),
    Embedded(&'static str, Vec<u8>),
}

impl Image {
    fn load(&self, loader: &FbxLoader, node: &Node, path: &str) -> Result<Texture, Error> {
        let name = match self {
            Self::Embedded(mime_type, bytes) => {
                return match &loader.load_texture {
                    Some(load) => load(&FbxImage::Embedded { mime_type, bytes }),
                    None => crate::loaders::TextureLoader::new().from_bytes(bytes, Some(mime_type)),
                };
            }
            Self::File(name) => name,
        };
        let url = format!("{path}{name}");
        if let Some(load) = &loader.load_texture {
            return load(&FbxImage::File(url));
        }
        let extension = node
            .text("FileName")
            .unwrap_or(name)
            .rsplit('.')
            .next()
            .unwrap_or_default();
        let manager = &loader.base.manager;
        let Some(handler) = manager.get_handler(&format!(".{}", extension.to_lowercase())) else {
            return manager.load_texture(url.as_ref());
        };
        let file = if handler.base().path.as_os_str().is_empty() {
            &url
        } else {
            name
        };
        let value = handler.load_any(file.as_ref())?;
        crate::loaders::texture_loader::handler_texture(value)
            .ok_or_else(|| error("Texture handler did not return a Texture"))?
    }
}

/// A string field that is neither absent nor empty.
fn text<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    node.text(key).filter(|text| !text.is_empty())
}

/// `parseImages()`. A video without a name is left out, where three throws.
fn images(file: &File) -> Result<HashMap<Id, Image>, Error> {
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
        match mime_type(name) {
            Some(mime_type) => embedded.insert(name, Image::Embedded(mime_type, bytes)),
            None => embedded.remove(name),
        };
    }
    let images = names.into_iter().map(|(id, name)| {
        let file = || Image::File(name.rsplit('\\').next().unwrap_or(name).to_string());
        (id, embedded.get(name).cloned().unwrap_or_else(file))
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
        "tga" => "image/tga",
        "webp" => "image/webp",
        _ => {
            eprintln!("FBXLoader: Image type \"{extension}\" is not supported.");
            return None;
        }
    })
}

/// `parseTextures( images )`.
fn textures(file: &File, loader: &FbxLoader, path: &str) -> Result<HashMap<Id, Texture>, Error> {
    let images = images(file)?;
    let mut textures = HashMap::new();
    for (id, node) in file.class("Texture") {
        let child = file.connections.of(id)?.children.first();
        let Some(image) = child.and_then(|child| images.get(&child.0)) else {
            eprintln!("FBXLoader: Undefined filename, skipping texture.");
            continue;
        };
        let texture = match image.load(loader, node, path) {
            Ok(texture) => texture,
            Err(error) => {
                eprintln!("FBXLoader: Skipping a texture: {error}");
                continue;
            }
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
pub(super) fn parse(file: &File, loader: &FbxLoader, path: &str) -> Result<Materials, Error> {
    let textures = textures(file, loader, path)?;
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
        "phong" => MeshBasicNodeMaterial::phong(white),
        "lambert" => MeshBasicNodeMaterial::lambert(white),
        _ => {
            eprintln!("THREE.FBXLoader: unknown material type \"{shading_model}\". Defaulting to MeshPhongMaterial.");
            MeshBasicNodeMaterial::phong(white)
        }
    };
    set_parameters(&mut material, node)?;
    for (child, relationship) in &file.connections.of(id)?.children {
        let relationship = relationship.as_deref().unwrap_or("undefined");
        let texture = texture(file, textures, *child)?;
        set_map(&mut material, relationship, texture);
    }
    material.name = node.attr_name.clone().unwrap_or_default().into();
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
    if let Some(shininess) = number("Shininess") {
        material.shininess = shininess;
    }
    if let Some(color) = color(node, "Specular", "SpecularColor", &["Color"])? {
        material.specular = color;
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
        eprintln!("THREE.FBXLoader: layered textures are not supported in three.js. Discarding all but first layer.");
        let first = file.connections.of(id)?.children.first();
        id = first
            .ok_or_else(|| error("A layered texture has no layers"))?
            .0;
    }
    Ok(textures.get(&id).cloned())
}

fn set_map(material: &mut MeshBasicNodeMaterial, relationship: &str, texture: Option<Texture>) {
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
        _ => {
            eprintln!("THREE.FBXLoader: {relationship} map is not supported, skipping texture.");
        }
    }
}
