//! `<effect>`s and the materials made of them.

use std::collections::HashMap;

use super::library::{Library, MaterialReference};
use super::{at, children, error, first, float, floats, key};
use crate::error::Error;
use crate::loaders::js_object::JsObject;
use crate::loaders::js_text::parse_int_auto;
use crate::loaders::xml::XmlElement;
use crate::materials::{MaterialKind, MeshBasicNodeMaterial, Side};
use crate::math::{Color, ColorSpace};
use crate::textures::{Texture, Wrapping};

/// A use of a texture: `<texture>`.
struct TextureUse {
    /// The sampler, or the image itself.
    id: String,
    /// `extra.technique`: how it is laid on, if the file says.
    placement: HashMap<String, f64>,
}

/// `parseEffectParameter()`'s result.
#[derive(Default)]
struct Parameter {
    color: Option<Vec<f64>>,
    float: Option<f64>,
    texture: Option<TextureUse>,
}

/// What a `<technique>` in the technique's `<extra>` says.
#[derive(Default)]
struct Extra {
    double_sided: Option<f64>,
    /// `Some( None )` for a bump map without a texture.
    bump: Option<Option<TextureUse>>,
}

struct Shader {
    kind: MaterialKind,
    parameters: JsObject<Parameter>,
    /// How to read `<transparent>`, and what is in it.
    transparent: Option<(String, Parameter)>,
}

#[derive(Default)]
struct Technique {
    shader: Option<Shader>,
    extra: Option<Extra>,
}

/// The `<profile_COMMON>` of an effect.
#[derive(Default)]
struct Profile {
    /// The image of each.
    surfaces: JsObject<Option<String>>,
    /// The surface of each.
    samplers: JsObject<Option<String>>,
    technique: Option<Technique>,
}

pub(super) struct Effect {
    profile: Option<Profile>,
}

/// `parseEffectParameterTextureExtraTechnique()`, over all of them.
fn placement(texture: &XmlElement) -> HashMap<String, f64> {
    let mut values = HashMap::new();
    let extras = children(texture, "extra");
    let techniques = extras.flat_map(|extra| children(extra, "technique"));
    for child in techniques.flat_map(|technique| technique.elements()) {
        let value = match &*child.name {
            "repeatU" | "repeatV" | "offsetU" | "offsetV" => float(child),
            "wrapU" | "wrapV" => match &*child.text_content().to_uppercase() {
                "TRUE" => 1.0,
                "FALSE" => 0.0,
                text => parse_int_auto(text),
            },
            _ => continue,
        };
        values.insert(child.name.clone(), value);
    }
    values
}

fn texture_use(element: &XmlElement) -> TextureUse {
    TextureUse {
        id: key(element, "texture").to_string(),
        placement: placement(element),
    }
}

fn parameter(element: &XmlElement) -> Parameter {
    let mut parameter = Parameter::default();
    for child in element.elements() {
        match &*child.name {
            "color" => parameter.color = Some(floats(child)),
            "float" => parameter.float = Some(float(child)),
            "texture" => parameter.texture = Some(texture_use(child)),
            _ => {}
        }
    }
    parameter
}

fn shader(element: &XmlElement, kind: MaterialKind) -> Shader {
    let mut shader = Shader {
        kind,
        parameters: JsObject::default(),
        transparent: None,
    };
    for child in element.elements() {
        match &*child.name {
            "emission" | "diffuse" | "specular" | "bump" | "ambient" | "shininess"
            | "transparency" => shader.parameters.set(&*child.name, parameter(child)),
            "transparent" => {
                let opaque = child.attribute("opaque").unwrap_or("A_ONE");
                shader.transparent = Some((opaque.to_string(), parameter(child)));
            }
            _ => {}
        }
    }
    shader
}

/// `parseEffectExtraTechnique( xml )`.
fn extra_technique(element: &XmlElement) -> Extra {
    let mut extra = Extra::default();
    for child in element.elements() {
        match &*child.name {
            "double_sided" => extra.double_sided = Some(parse_int_auto(&child.text_content())),
            "bump" => {
                let texture = children(child, "texture").last();
                extra.bump = Some(texture.map(|texture| texture_use(texture)));
            }
            _ => {}
        }
    }
    extra
}

fn technique(element: &XmlElement) -> Technique {
    let mut technique = Technique::default();
    for child in element.elements() {
        let kind = match &*child.name {
            "constant" => MaterialKind::Basic,
            "lambert" => MaterialKind::Lambert,
            "blinn" | "phong" => MaterialKind::Phong,
            "extra" => {
                let inner = children(child, "technique").last();
                technique.extra = inner.map(|inner| extra_technique(inner));
                continue;
            }
            _ => continue,
        };
        technique.shader = Some(shader(child, kind));
    }
    technique
}

fn profile(element: &XmlElement) -> Profile {
    let mut profile = Profile::default();
    for child in element.elements() {
        match &*child.name {
            "newparam" => {
                let sid = key(child, "sid");
                let text = |element: &XmlElement, name| {
                    let found = children(element, name).last();
                    found.map(|found| found.text_content())
                };
                for param in child.elements() {
                    match &*param.name {
                        "surface" => profile.surfaces.set(sid, text(param, "init_from")),
                        "sampler2D" => profile.samplers.set(sid, text(param, "source")),
                        _ => {}
                    }
                }
            }
            "technique" => profile.technique = Some(technique(child)),
            _ => {}
        }
    }
    profile
}

/// A number JavaScript takes for true.
fn truthy(value: f64) -> Option<f64> {
    (value != 0.0 && !value.is_nan()).then_some(value)
}

pub(super) type LoadImage<'a> = &'a dyn Fn(&str) -> Result<Texture, Error>;

impl Effect {
    /// `parseEffect( xml )`.
    pub fn parse(element: &XmlElement) -> Self {
        let common = children(element, "profile_COMMON").last();
        Self {
            profile: common.map(|common| profile(common)),
        }
    }
}

impl Profile {
    /// `getTexture( textureObject, colorSpace )`.
    fn texture(
        &self,
        library: &Library,
        load: LoadImage,
        texture: &TextureUse,
        color_space: Option<ColorSpace>,
    ) -> Result<Option<Texture>, Error> {
        let id = if let Some(sampler) = self.samplers.get(&texture.id) {
            let surface = sampler.as_deref().unwrap_or("undefined");
            let surface = self.surfaces.get(surface);
            let surface = surface.ok_or_else(|| error("a sampler has no surface"))?;
            surface.as_deref().unwrap_or("undefined")
        } else {
            eprintln!(
                "THREE.ColladaLoader: Undefined sampler. Access image directly (see #12530)."
            );
            &texture.id
        };
        let Some(image) = library.images.get(id) else {
            eprintln!("THREE.ColladaLoader: Couldn't find image with ID: {id}");
            return Ok(None);
        };
        let loaded = match load(image) {
            Ok(loaded) => loaded,
            Err(error) => {
                eprintln!("THREE.ColladaLoader: Skipping a texture: {error}");
                return Ok(None);
            }
        };
        let placement = &texture.placement;
        if placement.is_empty() {
            loaded.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
        } else {
            let value = |name: &str| placement.get(name).copied().and_then(truthy);
            let wrapping = |name: &str| match value(name) {
                Some(_) => Wrapping::Repeat,
                None => Wrapping::ClampToEdge,
            };
            loaded.set_wrapping(wrapping("wrapU"), wrapping("wrapV"));
            let or = |name: &str, default| value(name).unwrap_or(default);
            loaded.set_offset(or("offsetU", 0.0), or("offsetV", 0.0));
            loaded.set_repeat(or("repeatU", 1.0), or("repeatV", 1.0));
        }
        if let Some(color_space) = color_space {
            loaded.set_color_space(color_space);
        }
        Ok(Some(loaded))
    }
}

/// `color.fromArray( array )`.
fn color(values: &[f64]) -> Color {
    let [r, g, b] = first(values);
    Color::new(r, g, b)
}

/// `ColorManagement.colorSpaceToWorking( color, SRGBColorSpace )`.
fn to_working(color: &mut Color) {
    let Color { r, g, b, .. } = *color;
    color.set_rgb(r, g, b, ColorSpace::Srgb);
}

/// `buildMaterial( data )`.
pub(super) fn build(
    library: &Library,
    load: LoadImage,
    data: &MaterialReference,
) -> Result<MeshBasicNodeMaterial, Error> {
    let effect = data
        .effect
        .as_deref()
        .and_then(|id| library.effects.get(id));
    let profile = effect.and_then(|effect| effect.profile.as_ref());
    let technique = profile.and_then(|profile| profile.technique.as_ref());
    let shader = technique.and_then(|technique| technique.shader.as_ref());
    let (Some(profile), Some(technique), Some(shader)) = (profile, technique, shader) else {
        return Err(error(format!("material \"{}\" has no effect", data.name)));
    };

    let white = Color::new(1.0, 1.0, 1.0);
    let mut material = match shader.kind {
        MaterialKind::Phong => MeshBasicNodeMaterial::phong(white),
        MaterialKind::Lambert => MeshBasicNodeMaterial::lambert(white),
        _ => MeshBasicNodeMaterial::new(),
    };
    material.name = data.name.clone().into();
    // three sets these on any material; a basic one does not read them.
    let is_lit = shader.kind != MaterialKind::Basic;
    let texture = |parameter: &Parameter, color_space| {
        let used = parameter.texture.as_ref();
        let loaded = used.map(|used| profile.texture(library, load, used, color_space));
        loaded.transpose().map(Option::flatten)
    };
    let srgb = Some(ColorSpace::Srgb);
    for (name, parameter) in shader.parameters.iter() {
        let values = parameter.color.as_deref();
        match name {
            "diffuse" => {
                material.color = values.map_or(material.color, color);
                material.map = texture(parameter, srgb)?;
            }
            "specular" => {
                material.specular = values.map_or(material.specular, color);
                material.specular_map = texture(parameter, None)?;
            }
            "bump" if is_lit => material.normal_map = texture(parameter, None)?,
            "ambient" => material.light_map = texture(parameter, srgb)?,
            "shininess" => {
                let shininess = parameter.float.and_then(truthy);
                material.shininess = shininess.unwrap_or(material.shininess);
            }
            "emission" if is_lit => {
                material.emissive = values.map_or(material.emissive, color);
                material.emissive_map = texture(parameter, srgb)?;
            }
            _ => {}
        }
    }
    to_working(&mut material.color);
    // The default one too, which is in the working space already.
    to_working(&mut material.specular);
    to_working(&mut material.emissive);

    set_opacity(&mut material, shader)?;

    if let Some(extra) = &technique.extra {
        if let Some(double_sided) = extra.double_sided {
            material.side = if double_sided == 1.0 {
                Side::Double
            } else {
                Side::Front
            };
        }
        if let Some(bump) = &extra.bump {
            let bump = bump.as_ref();
            let bump = bump.ok_or_else(|| error("a bump map has no texture"))?;
            let map = profile.texture(library, load, bump, None)?;
            if is_lit {
                material.normal_map = map;
            }
        }
    }
    Ok(material)
}

/// `<transparent>` times `<transparency>`, either of which may be left out.
fn set_opacity(material: &mut MeshBasicNodeMaterial, shader: &Shader) -> Result<(), Error> {
    let transparency = shader.parameters.get("transparency");
    let factor = match (transparency, &shader.transparent) {
        (None, None) => return Ok(()),
        (None, Some(_)) => 1.0,
        (Some(transparency), _) => transparency.float.unwrap_or(f64::NAN),
    };
    let opaque_white: &[f64] = &[1.0; 4];
    let (opaque, color) = match &shader.transparent {
        None => ("A_ONE", opaque_white),
        // No alpha map is set (see #13792).
        Some((_, parameter)) if parameter.texture.is_some() => {
            material.transparent = true;
            return Ok(());
        }
        Some((opaque, parameter)) => {
            let color = parameter.color.as_deref();
            let color = color.ok_or_else(|| error("<transparent> has no color"))?;
            (&**opaque, color)
        }
    };
    let (red, alpha) = (at(color, 0.0), at(color, 3.0));
    match opaque {
        "A_ONE" => material.opacity = alpha * factor,
        "RGB_ZERO" => material.opacity = 1.0 - red * factor,
        "A_ZERO" => material.opacity = 1.0 - alpha * factor,
        "RGB_ONE" => material.opacity = red * factor,
        _ => eprintln!("THREE.ColladaLoader: Invalid opaque type \"{opaque}\" of transparent tag."),
    }
    if material.opacity < 1.0 {
        material.transparent = true;
    }
    Ok(())
}
