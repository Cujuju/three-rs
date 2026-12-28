//! Port of `three.js/examples/jsm/loaders/MTLLoader.js` — Wavefront material
//! libraries, as `MeshPhongMaterial`s for [`ObjLoader`](super::ObjLoader).
//!
//! `Kd`, `Ks`, `Ke`, `Ns`, `d`, `Tr`, `map_Kd`, `map_Ks`, `map_Ke`, `norm`,
//! `map_bump` / `bump`, `disp` and `map_d` set the material, with the `-s`,
//! `-o`, `-bm` and `-mm` texture options. The first texture of each kind is kept.
//! `Ka` and `illum` are read and, as upstream, not used.
//!
//! Textures are read when a material is made. One that cannot be read is
//! logged and replaced by one zeroed texel, as upstream draws it, so the
//! model still loads.
//! [`MtlLoader::set_texture_loader`] overrides the manager’s texture handlers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::js_text::{parse_float, split_whitespace_runs, trim};
use super::loader::{decode_text, impl_loader, path_url, LoaderBase, ParseFailure};
use super::{ConfigureLoader, Ktx2Texture, LoadingManager, TextureLoader};
use crate::error::Error;
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::{Color, ColorSpace};
use crate::textures::{Texture, Wrapping};

/// `manager.getHandler( url ).load( url )`.
type LoadTexture = Rc<dyn Fn(&str) -> Result<Texture, Error>>;

/// `MTLLoader~MaterialOptions`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MtlMaterialOptions {
    /// `side`: `FrontSide` when `None`.
    pub side: Option<Side>,
    /// `wrap`: the textures' wrapping, `RepeatWrapping` when `None`.
    pub wrap: Option<Wrapping>,
    /// `normalizeRGB`: `Ka`, `Kd` and `Ks` are 0–255.
    pub normalize_rgb: bool,
    /// `ignoreZeroRGBs`: leave out a `Ka`, `Kd` or `Ks` of `0 0 0`.
    pub ignore_zero_rgbs: bool,
    /// `invertTrProperty`: `Tr` is the opacity rather than the transparency.
    pub invert_tr_property: bool,
}

/// `new MTLLoader()`.
#[derive(Clone, Default)]
pub struct MtlLoader {
    base: LoaderBase,
    material_options: MtlMaterialOptions,
    load_texture: Option<LoadTexture>,
}

impl_loader!(MtlLoader);

impl MtlLoader {
    /// `new MTLLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.setMaterialOptions( value )`.
    pub fn set_material_options(&mut self, options: MtlMaterialOptions) -> &mut Self {
        self.material_options = options;
        self
    }

    /// Override the manager's texture handlers. Errors from this callback
    /// propagate to [`MaterialCreator::create`].
    pub fn set_texture_loader(
        &mut self,
        load: impl Fn(&str) -> Result<Texture, Error> + 'static,
    ) -> &mut Self {
        self.load_texture = Some(Rc::new(load));
        self
    }

    /// `loader.loadAsync( url )`, synchronously. Textures are looked up beside
    /// the file unless `path` or `resource_path` says otherwise.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<MaterialCreator, Error> {
        let url = url.as_ref();
        let path = if self.base.path.as_os_str().is_empty() {
            url.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        } else {
            &self.base.path
        };
        self.base
            .load_file(url, ParseFailure::GivenUrl, |_, bytes| {
                Ok(self.parse(&decode_text(bytes), path))
            })
    }

    /// `loader.parse( text, path )`.
    pub fn parse(&self, text: &str, path: impl AsRef<Path>) -> MaterialCreator {
        // Lines before the first `newmtl` go to an object nothing refers to.
        let mut materials: Vec<(String, Properties)> = Vec::new();
        let mut current: Option<usize> = None;

        for line in text.split('\n') {
            let line = trim(line);
            if line.is_empty() || line.starts_with('#') {
                continue; // Blank line or comment ignore
            }
            let (key, value) = line.split_once(' ').unwrap_or((line, ""));
            let key = key.to_lowercase();
            let value = trim(value);

            if key == "newmtl" {
                // A name given again starts over in the first one's place.
                let found = materials.iter().position(|(name, _)| name == value);
                let at = found.unwrap_or(materials.len());
                if found.is_some() {
                    materials[at].1.clear();
                } else {
                    materials.push((value.to_string(), Vec::new()));
                }
                current = Some(at);
            } else if let Some(at) = current {
                let value = if matches!(key.as_str(), "ka" | "kd" | "ks" | "ke") {
                    let parts = split_whitespace_runs(value);
                    Value::Color(
                        [0, 1, 2].map(|i| parts.get(i).map_or(f64::NAN, |v| parse_float(v))),
                    )
                } else {
                    Value::Text(value.to_string())
                };
                let info = &mut materials[at].1;
                match info.iter_mut().find(|(name, _)| *name == key) {
                    Some(property) => property.1 = value,
                    None => info.push((key, value)),
                }
            }
        }

        // JavaScript lists an object's integer keys first, in ascending order.
        materials.sort_by_key(|(name, _)| array_index(name).map_or(u64::MAX, u64::from));
        for (_, info) in &mut materials {
            convert(info, &self.material_options);
        }

        let base_url = if self.base.resource_path.as_os_str().is_empty() {
            path.as_ref().to_owned()
        } else {
            self.base.resource_path.clone()
        };
        MaterialCreator {
            manager: self.base.manager.clone(),
            base_url,
            options: self.material_options,
            load_texture: self.load_texture.clone(),
            infos: materials,
            materials: HashMap::new(),
        }
    }
}

/// A name that is a JavaScript array index: a canonical integer below 2³² − 1.
fn array_index(name: &str) -> Option<u32> {
    let index: u32 = name.parse().ok()?;
    (index != u32::MAX && index.to_string() == name).then_some(index)
}

/// One material's lines, by lower-case key.
type Properties = Vec<(String, Value)>;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Color([f64; 3]),
    Text(String),
}

/// `MaterialCreator.convert( materialsInfo )`, for one material.
fn convert(info: &mut Properties, options: &MtlMaterialOptions) {
    info.retain_mut(|(key, value)| {
        let Value::Color(rgb) = value else {
            return true;
        };
        if key == "ke" {
            return true;
        }
        if options.normalize_rgb {
            *rgb = rgb.map(|c| c / 255.0);
        }
        !(options.ignore_zero_rgbs && *rgb == [0.0; 3])
    });
}

/// `MTLLoader.MaterialCreator`: the materials of a library, made when first
/// asked for.
#[derive(Clone)]
pub struct MaterialCreator {
    manager: LoadingManager,
    base_url: PathBuf,
    options: MtlMaterialOptions,
    load_texture: Option<LoadTexture>,
    /// `materialsInfo`, in the object's key order.
    infos: Vec<(String, Properties)>,
    /// `creator.materials`: the materials made so far, which
    /// [`create`](Self::create) hands out copies of. A change made here before
    /// the OBJ is parsed reaches its objects.
    pub materials: HashMap<String, MeshBasicNodeMaterial>,
}

impl MaterialCreator {
    /// The library's material names: `Object.keys( creator.materialsInfo )`.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.infos.iter().map(|(name, _)| name.as_str())
    }

    /// `creator.preload()`: make every material now.
    pub fn preload(&mut self) -> Result<(), Error> {
        self.get_as_array().map(|_| ())
    }

    /// `creator.getIndex( materialName )`: its place in
    /// [`get_as_array`](Self::get_as_array), known here before that is called.
    pub fn get_index(&self, material_name: &str) -> Option<usize> {
        self.names().position(|name| name == material_name)
    }

    /// `creator.getAsArray()`.
    pub fn get_as_array(&mut self) -> Result<Vec<MeshBasicNodeMaterial>, Error> {
        let names: Vec<String> = self.names().map(str::to_string).collect();
        names.iter().map(|name| self.create(name)).collect()
    }

    /// `creator.create( materialName )`: the same material each time. A name
    /// that is not in the library gives a default one.
    pub fn create(&mut self, material_name: &str) -> Result<MeshBasicNodeMaterial, Error> {
        if let Some(material) = self.materials.get(material_name) {
            return Ok(material.clone());
        }
        let material = self.create_material(material_name)?;
        self.materials
            .insert(material_name.to_string(), material.clone());
        Ok(material)
    }

    /// `createMaterial_( materialName )`.
    fn create_material(&self, name: &str) -> Result<MeshBasicNodeMaterial, Error> {
        let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
        material.name = name.to_string().into();
        material.side = self.options.side.unwrap_or(Side::Front);

        let info = self.infos.iter().find(|(info_name, _)| info_name == name);
        for (key, value) in info.map_or(&[][..], |(_, info)| info) {
            let text = match value {
                Value::Color([r, g, b]) => {
                    let target = match key.as_str() {
                        "kd" => &mut material.color,
                        "ks" => &mut material.specular,
                        "ke" => &mut material.emissive,
                        _ => continue,
                    };
                    target.set_rgb(*r, *g, *b, ColorSpace::Srgb);
                    continue;
                }
                Value::Text(text) if text.is_empty() => continue,
                Value::Text(text) => text,
            };
            match key.as_str() {
                "map_kd" => self.set_map(&mut material, |m| &mut m.map, text, ColorSpace::Srgb)?,
                "map_ke" => {
                    self.set_map(
                        &mut material,
                        |m| &mut m.emissive_map,
                        text,
                        ColorSpace::Srgb,
                    )?;
                }
                "map_ks" => {
                    self.set_map(
                        &mut material,
                        |m| &mut m.specular_map,
                        text,
                        ColorSpace::NoColorSpace,
                    )?;
                }
                "norm" => {
                    self.set_map(
                        &mut material,
                        |m| &mut m.normal_map,
                        text,
                        ColorSpace::NoColorSpace,
                    )?;
                }
                "map_bump" | "bump" => {
                    self.set_map(
                        &mut material,
                        |m| &mut m.bump_map,
                        text,
                        ColorSpace::NoColorSpace,
                    )?;
                }
                "disp" => {
                    self.set_map(
                        &mut material,
                        |m| &mut m.displacement_map,
                        text,
                        ColorSpace::NoColorSpace,
                    )?;
                }
                "map_d" => {
                    self.set_map(
                        &mut material,
                        |m| &mut m.alpha_map,
                        text,
                        ColorSpace::NoColorSpace,
                    )?;
                    material.transparent = true;
                }
                "ns" => material.shininess = parse_float(text),
                "d" => {
                    let opacity = parse_float(text);
                    if opacity < 1.0 {
                        material.opacity = opacity;
                        material.transparent = true;
                    }
                }
                "tr" => {
                    let mut transparency = parse_float(text);
                    if self.options.invert_tr_property {
                        transparency = 1.0 - transparency;
                    }
                    if transparency > 0.0 {
                        material.opacity = 1.0 - transparency;
                        material.transparent = true;
                    }
                }
                _ => {}
            }
        }
        Ok(material)
    }

    /// `setMapForType( mapType, value )`.
    fn set_map(
        &self,
        material: &mut MeshBasicNodeMaterial,
        slot: impl Fn(&mut MeshBasicNodeMaterial) -> &mut Option<Texture>,
        value: &str,
        color_space: ColorSpace,
    ) -> Result<(), Error> {
        if slot(material).is_some() {
            return Ok(()); // Keep the first encountered texture
        }
        let params = TextureParams::parse(value);
        if let Some(bump_scale) = params.bump_scale {
            material.bump_scale = bump_scale;
        }
        if let Some((bias, scale)) = params.displacement {
            material.displacement_bias = bias;
            material.displacement_scale = scale;
        }

        let path = self.resolve_url(&params.url);
        let texture = self.load_map(&path)?;
        texture.set_repeat(params.scale.0, params.scale.1);
        texture.set_offset(params.offset.0, params.offset.1);
        let wrap = self.options.wrap.unwrap_or(Wrapping::Repeat);
        texture.set_wrapping(wrap, wrap);
        if color_space == ColorSpace::Srgb {
            texture.set_color_space(color_space);
        }
        *slot(material) = Some(texture);
        Ok(())
    }

    fn load_map(&self, path: &Path) -> Result<Texture, Error> {
        let url = path_url(path);
        if let Some(load) = &self.load_texture {
            return load(&url);
        }
        let result = if let Some(handler) = self.manager.get_handler(&url) {
            match handler.load_any(path) {
                Ok(value) => match value.downcast::<Texture>() {
                    Ok(texture) => Ok(*texture),
                    Err(value) => value
                        .downcast::<Ktx2Texture>()
                        .map_err(|_| {
                            Error::image(path, "MTL texture handler did not return a Texture")
                        })?
                        .into_texture(),
                },
                Err(error) => Err(error),
            }
        } else {
            TextureLoader.load_with(&LoaderBase::new(self.manager.clone()), path)
        };
        Ok(result.unwrap_or_else(|error| {
            eprintln!("THREE.MTLLoader: {error}");
            // What the renderer draws upstream for a texture with no image.
            Texture::new(1, 1, Some(vec![0; 4]))
        }))
    }

    /// `resolveURL( baseUrl, url )`.
    fn resolve_url(&self, url: &str) -> PathBuf {
        let is_absolute = ["http://", "https://"].iter().any(|scheme| {
            url.get(..scheme.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
        });
        if url.is_empty() || is_absolute {
            PathBuf::from(url)
        } else {
            self.base_url.join(url)
        }
    }
}

/// `getTextureParams( value, matParams )`' result.
struct TextureParams {
    scale: (f64, f64),
    offset: (f64, f64),
    bump_scale: Option<f64>,
    /// `( displacementBias, displacementScale )`.
    displacement: Option<(f64, f64)>,
    url: String,
}

impl TextureParams {
    fn parse(value: &str) -> Self {
        let mut items = split_whitespace_runs(value);
        // The option's numbers, with it and its values removed from the items.
        let mut take = |option: &str, values: usize| {
            let at = items.iter().position(|item| *item == option)?;
            let number = |i: usize| items.get(at + i).map_or(f64::NAN, |v| parse_float(v));
            let pair = (number(1), number(2));
            items.drain(at..(at + 1 + values).min(items.len()));
            Some(pair)
        };
        let bump_scale = take("-bm", 1).map(|(scale, _)| scale);
        let displacement = take("-mm", 2);
        // `-s` and `-o` are expected to have 3 values.
        let scale = take("-s", 3).unwrap_or((1.0, 1.0));
        let offset = take("-o", 3).unwrap_or((0.0, 0.0));
        Self {
            scale,
            offset,
            bump_scale,
            displacement,
            url: trim(&items.join(" ")).to_string(),
        }
    }
}
