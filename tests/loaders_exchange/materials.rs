//! The Rust half of `tests/exchange/materials.mjs`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::core::ObjectRef;
use three_rs::loaders::{Loader, LoaderSettings, LoadingManager};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};
use three_rs::math::{Color, ColorSpace};
use three_rs::textures::{MinFilter, Texture, TextureFilter, Wrapping};
use three_rs::Error;

use crate::describe::{materials, number, numbers};

/// What was asked for, by the texture it got.
#[derive(Clone, Default)]
pub struct Requests(Rc<RefCell<HashMap<usize, Value>>>);

impl Requests {
    /// A texture for a request, which it remembers.
    pub fn texture(&self, request: Value) -> Texture {
        let texture = Texture::new(1, 1, Some(vec![0; 4]));
        self.0.borrow_mut().insert(texture.id(), request);
        texture
    }

    /// A manager that answers every request for a texture by remembering it.
    pub fn manager(&self) -> LoadingManager {
        let manager = LoadingManager::new();
        manager.add_handler(
            |_| true,
            Recorder {
                settings: LoaderSettings::default(),
                requests: self.clone(),
            },
        );
        manager
    }

    /// The materials of every mesh.
    pub fn all_materials(&self, scene: &ObjectRef) -> Vec<Value> {
        let mut out = Vec::new();
        scene.traverse(&mut |node| {
            out.extend(materials(&node.borrow()).map(|m| self.material(m)));
        });
        out
    }

    /// `texture( t )`.
    pub fn describe(&self, texture: Option<&Texture>) -> Value {
        let Some(texture) = texture else {
            return Value::Null;
        };
        // `src/constants.js`.
        let wrap = |wrapping| match wrapping {
            Wrapping::Repeat => 1000,
            Wrapping::ClampToEdge => 1001,
            Wrapping::MirroredRepeat => 1002,
        };
        let t = texture.borrow();
        let mag = match t.mag_filter {
            TextureFilter::Nearest => 1003,
            TextureFilter::Linear => 1006,
        };
        let min = match t.min_filter {
            MinFilter::Nearest => 1003,
            MinFilter::Linear => 1006,
            MinFilter::LinearMipmapLinear => 1008,
            other => panic!("no loader here sets {other:?}"),
        };
        let mut out = json!({
            "transform": numbers(&[t.offset.x, t.offset.y, t.repeat.x, t.repeat.y]),
            "wrap": [wrap(t.wrap_s), wrap(t.wrap_t)],
            "filters": [mag, min],
            "mipmaps": t.generate_mipmaps,
            "srgb": t.color_space == ColorSpace::Srgb,
        });
        if let Some(request) = self.0.borrow().get(&texture.id()) {
            out["request"] = request.clone();
        }
        out
    }

    /// `material( m )`.
    pub fn material(&self, m: &MeshBasicNodeMaterial) -> Value {
        use MaterialKind::{Basic, Lambert, Phong, Physical, Standard};
        let kind = match m.kind {
            Phong => "MeshPhongMaterial",
            Lambert => "MeshLambertMaterial",
            Standard => "MeshStandardMaterial",
            Physical => "MeshPhysicalMaterial",
            // Only lines are not lit.
            Basic => "LineBasicMaterial",
            other => panic!("no loader here makes a {other:?}"),
        };
        let color = |c: &Color| numbers(&[c.r, c.g, c.b]);
        let of = |kinds: &[MaterialKind], value: Value| {
            if kinds.contains(&m.kind) {
                value
            } else {
                Value::Null
            }
        };
        let maps = [
            &m.map,
            &m.ao_map,
            &m.bump_map,
            &m.normal_map,
            &m.emissive_map,
            &m.specular_map,
            &m.alpha_map,
        ];
        json!({
            "type": kind,
            "color": color(&m.color),
            "opacity": number(m.opacity),
            "transparent": m.transparent,
            "vertexColors": m.vertex_colors,
            "flatShading": m.flat_shading,
            "emissive": of(&[Phong, Lambert, Standard, Physical], color(&m.emissive)),
            "emissiveIntensity": of(&[Phong, Lambert, Standard, Physical], number(m.emissive_intensity)),
            "reflectivity": of(&[Phong, Lambert], number(m.reflectivity)),
            "bumpScale": of(&[Phong, Lambert, Standard, Physical], number(m.bump_scale)),
            "specular": of(&[Phong], color(&m.specular)),
            "shininess": of(&[Phong], number(m.shininess)),
            "roughness": of(&[Standard, Physical], number(m.roughness)),
            "metalness": of(&[Standard, Physical], number(m.metalness)),
            "maps": maps.map(|map| self.describe(map.as_ref())),
        })
    }
}

/// A texture loader that loads nothing.
struct Recorder {
    settings: LoaderSettings,
    requests: Requests,
}

impl Loader for Recorder {
    type Output = Texture;

    fn settings(&self) -> &LoaderSettings {
        &self.settings
    }

    fn settings_mut(&mut self) -> &mut LoaderSettings {
        &mut self.settings
    }

    fn load(&self, url: &Path) -> Result<Texture, Error> {
        // The cases have forward slashes.
        let url = url.to_string_lossy().replace('\\', "/");
        Ok(self.requests.texture(json!(url)))
    }
}
