//! r187 MaterialLoader and Material.fromJSON for the renderer's material types.

mod constants;
mod parse;
pub(super) use parse::rotation;

use std::collections::HashMap;
use std::path::Path;

use super::loader::{impl_loader, LoaderBase, ParseFailure};
use crate::materials::MeshBasicNodeMaterial as Material;
use crate::math::Color;
use crate::nodes::TextureSource;
use crate::Error;
use serde_json::Value;

/// The renderable material and its serialized identity (distinct from Material.id).
#[derive(Debug)]
pub struct LoadedMaterial {
    /// Source class, including the distinction between line and mesh basics.
    pub material_type: String,
    /// Source UUID, when supplied.
    pub uuid: Option<String>,
    /// Application data, defaulting to an empty object.
    pub user_data: Value,
    /// The renderer's material value.
    pub material: Material,
}

/// Parses built-in material JSON. Supply texture handles separately, as in
/// three.js. Embedded image and texture catalogs belong to the scene loader.
#[derive(Debug, Clone, Default)]
pub struct MaterialLoader {
    base: LoaderBase,
    textures: HashMap<String, TextureSource>,
}

impl_loader!(MaterialLoader);

impl MaterialLoader {
    /// An empty texture dictionary and the default loading manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the UUID dictionary. PBR envMap accepts Cube or equirectangular Texture2D.
    pub fn set_textures(mut self, textures: HashMap<String, TextureSource>) -> Self {
        self.textures = textures;
        self
    }

    /// Load one JSON document synchronously.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<LoadedMaterial, Error> {
        self.base
            .load_json(url.as_ref(), ParseFailure::GivenUrl, |json| {
                self.parse(&json)
            })
    }

    /// Construct the corresponding renderer defaults. There is no generic
    /// Material fallback or custom class registry in the port.
    pub fn create_material_from_type(kind: &str) -> Result<Material, Error> {
        let white = Color::new(1.0, 1.0, 1.0);
        Ok(match kind {
            "MeshBasicMaterial" => Material::new(),
            "MeshStandardMaterial" => Material::standard(white, 1.0, 0.0),
            "MeshPhysicalMaterial" => Material {
                reflectivity: 0.5,
                ..Material::physical(white, 1.0, 0.0)
            },
            "MeshPhongMaterial" => Material::phong(white),
            "MeshLambertMaterial" => Material::lambert(white),
            "MeshToonMaterial" => Material::toon(white, None),
            "MeshMatcapMaterial" => Material::matcap(None),
            "MeshNormalMaterial" => Material::normal(),
            "MeshDepthMaterial" => Material::depth(),
            "LineBasicMaterial" => Material::line(white),
            "LineDashedMaterial" => Material::line_dashed(white),
            "SpriteMaterial" => Material::sprite(),
            // PointsMaterial differs from PointsNodeMaterial.
            "PointsMaterial" => Material {
                transparent: false,
                ..Material::points()
            },
            "ShadowMaterial" => Material::shadow(),
            _ => {
                return Err(Error::Material {
                    reason: format!("unsupported material type {kind}"),
                })
            }
        })
    }
}
