//! Materials from `UsdPreviewSurface` and Arnold's OpenPBR surface, and the
//! textures connected to them.

use super::composer::Composer;
use super::stage::{clean, Attributes};
use super::transform::radians;
use super::value::{at, Value};
use super::{error, Asset, MAX_NESTING};
use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace, Vector2};
use crate::textures::{Texture, Wrapping};

const MICROMETERS_TO_NANOMETERS: f64 = 1000.0;
/// The primvars that are not the first set of UVs.
const UV_CHANNELS: [(&str, usize); 2] = [("st1", 1), ("st2", 2)];

/// A texture found. `texture` is `None` for one that could not be read.
#[derive(Clone)]
pub(super) struct Loaded {
    texture: Option<Texture>,
    /// `inputs:scale`, if JavaScript takes it for true.
    scale: Option<Value>,
}

impl Loaded {
    /// The color a texture is multiplied by.
    fn color(&self) -> Option<Color> {
        self.scale.as_ref().and_then(color)
    }
}

fn color(value: &Value) -> Option<Color> {
    let [r, g, b] = value.color()?;
    Some(Color::new(r, g, b))
}

fn white() -> Color {
    Color::new(1.0, 1.0, 1.0)
}

/// `new MeshPhysicalMaterial()`.
fn default_material() -> MeshBasicNodeMaterial {
    MeshBasicNodeMaterial::physical(white(), 1.0, 0.0)
}

/// The attribute, if it is a number.
fn number(attributes: &Attributes, name: &str) -> Option<f64> {
    attributes.get(name).map(Value::number)
}

/// The attribute, if it is a number over zero.
fn positive(attributes: &Attributes, name: &str) -> Option<f64> {
    number(attributes, name).filter(|&value| value > 0.0)
}

fn text<'v>(attributes: &'v Attributes, name: &str) -> &'v str {
    attributes.get(name).and_then(Value::text).unwrap_or("")
}

/// `_getWrapMode( wrapValue )`.
fn wrapping(attributes: &Attributes, name: &str) -> Wrapping {
    match text(attributes, name) {
        "mirror" => Wrapping::MirroredRepeat,
        "clamp" => Wrapping::ClampToEdge,
        _ => Wrapping::Repeat,
    }
}

/// `path.split( '.' )[ 0 ]`.
fn prim_of(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

impl<'a> Composer<'a> {
    /// `_buildMaterial( meshPath, fields )`.
    pub fn material(&mut self, path: &str) -> Result<MeshBasicNodeMaterial, Error> {
        let bound = self.stage.material_of(path);
        let bound = bound.or_else(|| {
            let prefix = format!("{path}/");
            let paths = self.stage.paths.iter().map(|(path, _)| *path);
            let below = paths.filter(|path| path.starts_with(&prefix));
            let bindings = below.filter(|path| path.ends_with(".material:binding"));
            let targets = bindings.filter_map(|path| self.stage.target(path));
            self.pick_best_material(&targets.collect::<Vec<_>>())
        });
        let bound = bound.filter(|path| !path.is_empty());
        self.material_at(bound.or_else(|| self.root_material(path)))
    }

    /// `_pickBestMaterial( materialPaths )`: the first with a texture.
    fn pick_best_material(&self, paths: &[&'a str]) -> Option<&'a str> {
        let has_texture = |material: &&&str| {
            let mut shaders = self.stage.shaders.get(**material).into_iter().flatten();
            shaders.any(|shader| {
                let attributes = self.stage.attributes(shader);
                let file = attributes.get("inputs:file");
                text(&attributes, "info:id") == "UsdUVTexture" && file.is_some_and(Value::is_truthy)
            })
        };
        paths.iter().find(has_texture).or(paths.first()).copied()
    }

    /// `_buildMaterialForPath( materialPath )`.
    pub fn material_at(&mut self, path: Option<&str>) -> Result<MeshBasicNodeMaterial, Error> {
        let mut material = default_material();
        let shaders = path.and_then(|path| self.stage.shaders.get(path));
        for shader in shaders.cloned().unwrap_or_default() {
            let attributes = self.stage.attributes(shader);
            match text(&attributes, "info:id") {
                "UsdPreviewSurface" | "ND_UsdPreviewSurface_surfaceshader" => {
                    self.apply_preview_surface(&mut material, shader, &attributes)?;
                }
                "arnold:openpbr_surface" => {
                    self.apply_open_pbr_surface(&mut material, shader, &attributes)?;
                }
                _ => {}
            }
        }
        Ok(material)
    }

    /// The texture a `UsdPreviewSurface` input is connected to.
    fn preview_input(
        &mut self,
        shader: &str,
        input: &str,
        color_space: ColorSpace,
    ) -> Result<Option<Loaded>, Error> {
        let connections = self.stage.connections(&format!("{shader}.inputs:{input}"));
        let Some(connection) = connections.first() else {
            return Ok(None);
        };
        let loaded = self.preview_texture(connection)?;
        Ok(loaded.inspect(|loaded| set_color_space(loaded, color_space)))
    }

    /// The texture an OpenPBR input is connected to: the first there is.
    fn open_pbr_input(
        &mut self,
        shader: &str,
        input: &str,
        color_space: ColorSpace,
    ) -> Result<Option<Loaded>, Error> {
        for connection in self.stage.connections(&format!("{shader}.inputs:{input}")) {
            if let Some(loaded) = self.open_pbr_texture(connection, 0)? {
                set_color_space(&loaded, color_space);
                return Ok(Some(loaded));
            }
        }
        Ok(None)
    }

    /// `_applyPreviewSurface( material, shaderPath )`.
    fn apply_preview_surface(
        &mut self,
        material: &mut MeshBasicNodeMaterial,
        shader: &str,
        attributes: &Attributes,
    ) -> Result<(), Error> {
        let input_color = |name: &str| attributes.get(name).and_then(color);
        // A texture's scale is the color it is multiplied by.
        if let Some(loaded) = self.preview_input(shader, "diffuseColor", ColorSpace::Srgb)? {
            material.color = loaded.color().unwrap_or(material.color);
            material.map = loaded.texture;
        } else if let Some(color) = input_color("inputs:diffuseColor") {
            material.color = color;
        }
        if let Some(loaded) = self.preview_input(shader, "emissiveColor", ColorSpace::Srgb)? {
            material.emissive = match &loaded.scale {
                Some(scale) => color(scale).unwrap_or(material.emissive),
                None => white(),
            };
            material.emissive_map = loaded.texture;
        } else if let Some(color) = input_color("inputs:emissiveColor") {
            material.emissive = color;
        }
        if let Some(loaded) = self.preview_input(shader, "normal", ColorSpace::NoColorSpace)? {
            if let Some(scale) = &loaded.scale {
                let scale = scale.numbers().unwrap_or_default();
                material.normal_scale = Vector2::new(at(&scale, 0.0), at(&scale, 1.0));
            }
            material.normal_map = loaded.texture;
        }
        if let Some(loaded) = self.preview_input(shader, "roughness", ColorSpace::NoColorSpace)? {
            material.roughness_map = loaded.texture;
            material.roughness = 1.0;
        } else if let Some(roughness) = number(attributes, "inputs:roughness") {
            material.roughness = roughness;
        }
        if let Some(loaded) = self.preview_input(shader, "metallic", ColorSpace::NoColorSpace)? {
            material.metalness_map = loaded.texture;
            material.metalness = 1.0;
        } else if let Some(metalness) = number(attributes, "inputs:metallic") {
            material.metalness = metalness;
        }
        if let Some(loaded) = self.preview_input(shader, "occlusion", ColorSpace::NoColorSpace)? {
            material.ao_map = loaded.texture;
        }
        if let Some(ior) = number(attributes, "inputs:ior") {
            material.ior = ior;
        }
        if let Some(loaded) = self.preview_input(shader, "specularColor", ColorSpace::Srgb)? {
            material.specular_color = loaded.color().unwrap_or(material.specular_color);
            material.specular_color_map = loaded.texture;
        } else if let Some(color) = input_color("inputs:specularColor") {
            material.specular_color = color;
        }
        if let Some(clearcoat) = number(attributes, "inputs:clearcoat") {
            material.clearcoat = clearcoat;
        }
        if let Some(roughness) = number(attributes, "inputs:clearcoatRoughness") {
            material.clearcoat_roughness = roughness;
        }
        // Opacity that is connected is the color map's alpha.
        let connections = self.stage.connections(&format!("{shader}.inputs:opacity"));
        if !connections.is_empty() {
            if let Some(threshold) = positive(attributes, "inputs:opacityThreshold") {
                material.alpha_test = threshold;
                material.transparent = false;
            } else {
                material.transparent = true;
            }
        } else if let Some(opacity) = number(attributes, "inputs:opacity").filter(|&o| o < 1.0) {
            material.transparent = true;
            material.opacity = opacity;
        }
        Ok(())
    }

    /// `_applyOpenPBRSurface( material, shaderPath )`.
    fn apply_open_pbr_surface(
        &mut self,
        material: &mut MeshBasicNodeMaterial,
        shader: &str,
        attributes: &Attributes,
    ) -> Result<(), Error> {
        let color = |name: &str| attributes.get(name).and_then(color);
        let only_number = |name: &str| match attributes.get(name) {
            Some(Value::Number(value)) => Some(*value),
            _ => None,
        };
        let number = |name: &str| number(attributes, name);
        let positive = |name: &str| positive(attributes, name);
        if let Some(loaded) = self.open_pbr_input(shader, "base_color", ColorSpace::Srgb)? {
            material.color = loaded.color().unwrap_or(material.color);
            material.map = loaded.texture;
        } else if let Some(color) = color("inputs:base_color") {
            material.color = color;
        }
        if let Some(loaded) =
            self.open_pbr_input(shader, "base_metalness", ColorSpace::NoColorSpace)?
        {
            material.metalness_map = loaded.texture;
        } else if let Some(metalness) = only_number("inputs:base_metalness") {
            material.metalness = metalness;
        }
        if let Some(loaded) =
            self.open_pbr_input(shader, "specular_roughness", ColorSpace::NoColorSpace)?
        {
            material.roughness_map = loaded.texture;
        } else if let Some(roughness) = only_number("inputs:specular_roughness") {
            material.roughness = roughness;
        }
        let luminance = positive("inputs:emission_luminance");
        if let Some(loaded) = self.open_pbr_input(shader, "emission_color", ColorSpace::Srgb)? {
            material.emissive_map = loaded.texture;
            material.emissive_intensity = luminance.unwrap_or(material.emissive_intensity);
        } else {
            let Color { r, g, b, .. } = color("inputs:emission_color").unwrap_or(material.emissive);
            let luminance = luminance.unwrap_or(1.0);
            material.emissive = Color::new(r * luminance, g * luminance, b * luminance);
        }
        if let Some(weight) = positive("inputs:transmission_weight") {
            material.transmission = weight;
            let depth = number("inputs:transmission_depth");
            material.thickness = depth.unwrap_or(material.thickness);
            if let Some(color) = color("inputs:transmission_color") {
                material.attenuation_color = color;
                let depth = depth.filter(|depth| *depth != 0.0 && !depth.is_nan());
                material.attenuation_distance = depth.unwrap_or(1.0);
            }
        }
        if let Some(opacity) = number("inputs:geometry_opacity").filter(|&o| o < 1.0) {
            material.opacity = opacity;
            material.transparent = true;
        }
        material.ior = number("inputs:specular_ior").unwrap_or(material.ior);
        if let Some(weight) = positive("inputs:coat_weight") {
            material.clearcoat = weight;
            let roughness = number("inputs:coat_roughness");
            material.clearcoat_roughness = roughness.unwrap_or(material.clearcoat_roughness);
        }
        if let Some(weight) = positive("inputs:thin_film_weight") {
            material.iridescence = weight;
            let ior = number("inputs:thin_film_ior");
            material.iridescence_ior = ior.unwrap_or(material.iridescence_ior);
            if let Some(thickness) = number("inputs:thin_film_thickness") {
                material.iridescence_thickness_range = [thickness * MICROMETERS_TO_NANOMETERS; 2];
            }
        }
        let weight = number("inputs:specular_weight");
        material.specular_intensity = weight.unwrap_or(material.specular_intensity);
        material.specular_color = color("inputs:specular_color").unwrap_or(material.specular_color);
        let anisotropy = positive("inputs:specular_roughness_anisotropy");
        material.anisotropy = anisotropy.unwrap_or(material.anisotropy);
        if let Some(loaded) =
            self.open_pbr_input(shader, "geometry_normal", ColorSpace::NoColorSpace)?
        {
            material.normal_map = loaded.texture;
        }
        Ok(())
    }

    /// `_getTextureFromOpenPBRConnection( connPath )`.
    fn open_pbr_texture(&mut self, path: &str, depth: usize) -> Result<Option<Loaded>, Error> {
        if depth > MAX_NESTING {
            return Err(error("a material's nodes are connected in a loop"));
        }
        let path = clean(path);
        let shader = prim_of(&path);
        let Some(spec) = self.stage.specs.get(shader) else {
            return Ok(None);
        };
        let attributes = self.stage.attributes(shader);
        let id = text(&attributes, "info:id");
        let next = if spec.type_name() == "NodeGraph" {
            Some(path.split('.').nth(1).unwrap_or("undefined"))
        } else if id == "arnold:image" {
            return self.texture_at(text(&attributes, "inputs:filename"));
        } else if id.starts_with("ND_image_") {
            return self.texture_at(text(&attributes, "inputs:file"));
        } else if id.starts_with("ND_convert_") {
            Some("inputs:in")
        } else {
            match id {
                "MayaND_fileTexture_color4" => Some("inputs:inColor"),
                "arnold:bump2d" => Some("inputs:bump_map"),
                "arnold:color_correct" => Some("inputs:input"),
                _ => None,
            }
        };
        if let Some(next) = next {
            let connections = self.stage.connections(&format!("{shader}.{next}"));
            return match connections.first() {
                Some(connection) => self.open_pbr_texture(connection, depth + 1),
                None => Ok(None),
            };
        }
        // A node inside an image's.
        let parent = super::directory(shader);
        if parent.is_empty() || self.stage.specs.get(parent).is_none() {
            return Ok(None);
        }
        let attributes = self.stage.attributes(parent);
        if text(&attributes, "info:id") != "arnold:image" {
            return Ok(None);
        }
        self.texture_at(text(&attributes, "inputs:filename"))
    }

    /// `_loadTextureFromPath( filePath )`.
    fn texture_at(&mut self, file: &str) -> Result<Option<Loaded>, Error> {
        if file.is_empty() {
            return Ok(None);
        }
        if let Some(loaded) = self.textures.get(file) {
            return Ok(loaded.clone());
        }
        let texture = self.find_texture(file);
        let loaded = texture.map(|texture| Loaded {
            texture,
            scale: None,
        });
        self.textures.insert(file.to_string(), loaded.clone());
        Ok(loaded)
    }

    /// `_getTextureFromConnection( connPath )`.
    fn preview_texture(&mut self, path: &str) -> Result<Option<Loaded>, Error> {
        let shader = prim_of(path);
        if self.stage.specs.get(shader).is_none() {
            return Ok(None);
        }
        let attributes = self.stage.attributes(shader);
        let file = text(&attributes, "inputs:file");
        if text(&attributes, "info:id") != "UsdUVTexture" || file.is_empty() {
            return Ok(None);
        }
        let (transform, channel) = self.texture_coordinates(shader);
        let mut key = file.to_string();
        let [scale, bias] = [("scale", ":s"), ("bias", ":b")].map(|(name, mark)| {
            let value = attributes.get(&format!("inputs:{name}"));
            let value = value.filter(|value| value.is_truthy())?;
            let Some(numbers) = value.numbers() else {
                return Some(Err(error(format!("a texture's {name} is not a vector"))));
            };
            let numbers: Vec<_> = numbers.iter().map(f64::to_string).collect();
            key = format!("{key}{mark}{}", numbers.join(","));
            Some(Ok(value.clone()))
        });
        let scale = scale.transpose()?;
        bias.transpose()?;
        if let Some(loaded) = self.textures.get(&key) {
            return Ok(loaded.clone());
        }
        let texture = self.find_texture(file);
        if let Some(Some(texture)) = &texture {
            let wrap = |name| wrapping(&attributes, name);
            texture.set_wrapping(wrap("inputs:wrapS"), wrap("inputs:wrapT"));
            if let Some(transform) = transform {
                apply_transform(texture, &transform);
            }
            texture.set_channel(channel);
        }
        let loaded = texture.map(|texture| Loaded { texture, scale });
        self.textures.insert(key, loaded.clone());
        Ok(loaded)
    }

    /// The `UsdTransform2d` a texture's coordinates go through, if any, and
    /// the set of UVs they are.
    fn texture_coordinates(&self, texture: &str) -> (Option<Attributes>, usize) {
        let connected = |path: String| {
            let connection = *self.stage.connections(&path).first()?;
            Some(prim_of(&clean(connection)).to_string())
        };
        let channel = |attributes: &Attributes| {
            let name = text(attributes, "inputs:varname");
            let channel = UV_CHANNELS.iter().find(|(primvar, _)| *primvar == name);
            channel.map_or(0, |(_, channel)| *channel)
        };
        let Some(node) = connected(format!("{texture}.inputs:st")) else {
            return (None, 0);
        };
        let attributes = self.stage.attributes(&node);
        match text(&attributes, "info:id") {
            "UsdTransform2d" => {
                let reader = connected(format!("{node}.inputs:in"));
                let reader = reader.map(|reader| self.stage.attributes(&reader));
                (Some(attributes), reader.as_ref().map_or(0, channel))
            }
            "UsdPrimvarReader_float2" => (None, channel(&attributes)),
            _ => (None, 0),
        }
    }

    /// `_loadTexture( filePath, … )`; `None` if there is no such file.
    fn find_texture(&self, file: &str) -> Option<Option<Texture>> {
        let file = file.strip_prefix('@').unwrap_or(file);
        let file = file.strip_suffix('@').unwrap_or(file);
        let path = self.resolve(file);
        let name = super::stage::name_of(file);
        let own = [&*path, file].into_iter();
        let mut own = own.filter_map(|path| Some((path, self.assets.get(path)?)));
        let by_name = || self.assets.iter().find(|(path, _)| path.ends_with(name));
        let resolved;
        let (url, bytes) = match own.next().or_else(by_name) {
            Some((path, Asset::Image(bytes))) => (path, Some(bytes.as_slice())),
            Some((_, Asset::Layer(_))) => return None,
            None if !self.base_path.is_empty() => (&*path, None),
            None => {
                resolved = self.loader.base.manager.resolve_url(name);
                if resolved == name {
                    eprintln!("THREE.USDLoader: Texture not found: {file}");
                    return None;
                }
                (resolved.as_str(), None)
            }
        };
        let texture = match (&self.loader.load_texture, bytes) {
            (Some(load), _) => load(url, bytes),
            (None, Some(bytes)) => super::TextureLoader::new().from_bytes(bytes, None),
            (None, None) if self.base_path.is_empty() => {
                let request = self
                    .loader
                    .base
                    .start_resolved(name.as_ref(), url.into(), None);
                super::TextureLoader::from_request(request)
            }
            (None, None) => self.loader.base.manager.load_texture(url.as_ref()),
        };
        Some(match texture {
            Ok(texture) => Some(texture),
            Err(error) => {
                eprintln!("THREE.USDLoader: Failed to load texture {url}: {error}");
                None
            }
        })
    }
}

fn set_color_space(loaded: &Loaded, color_space: ColorSpace) {
    if let Some(texture) = &loaded.texture {
        texture.set_color_space(color_space);
    }
}

/// `_applyTextureTransforms( texture, attrs )`.
fn apply_transform(texture: &Texture, attributes: &Attributes) {
    let pair = |name: &str| {
        let values = attributes.get(name)?.numbers()?;
        values.first_chunk::<2>().copied()
    };
    if let Some([x, y]) = pair("inputs:scale") {
        texture.set_repeat(x, y);
    }
    if let Some([x, y]) = pair("inputs:translation") {
        texture.set_offset(x, y);
    }
    if let Some(Value::Number(degrees)) = attributes.get("inputs:rotation") {
        texture.set_rotation(radians(*degrees));
    }
}
