//! The Rust half of `tests/exchange/materials.mjs`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};
use three_rs::math::{Color, ColorSpace};
use three_rs::textures::{MinFilter, Texture, TextureFilter, Wrapping};

use crate::describe::{array, number, numbers};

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

    /// As [`texture`](Self::texture), for an image of the file's own.
    pub fn embedded(&self, bytes: &[u8], mime_type: &str) -> Texture {
        self.texture(json!({ "type": mime_type, "bytes": array(bytes) }))
    }

    fn describe(&self, texture: Option<&Texture>) -> Value {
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
        json!({
            "request": self.0.borrow()[&texture.id()],
            "transform": numbers(&[t.offset.x, t.offset.y, t.repeat.x, t.repeat.y]),
            "wrap": [wrap(t.wrap_s), wrap(t.wrap_t)],
            "filters": [mag, min],
            "mipmaps": t.generate_mipmaps,
            "srgb": t.color_space == ColorSpace::Srgb,
        })
    }

    /// `material( m )`.
    pub fn material(&self, m: &MeshBasicNodeMaterial) -> Value {
        use MaterialKind::{Basic, Lambert, Phong, Standard};
        let kind = match m.kind {
            Phong => "MeshPhongMaterial",
            Lambert => "MeshLambertMaterial",
            Standard => "MeshStandardMaterial",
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
        let mut out = json!({
            "type": kind,
            "name": m.name,
            "color": color(&m.color),
            "opacity": number(m.opacity),
            "transparent": m.transparent,
            "vertexColors": m.vertex_colors,
            "flatShading": m.flat_shading,
            "emissive": of(&[Phong, Lambert, Standard], color(&m.emissive)),
            "emissiveIntensity": of(&[Phong, Lambert, Standard], number(m.emissive_intensity)),
            "reflectivity": of(&[Phong, Lambert], number(m.reflectivity)),
            "bumpScale": of(&[Phong, Lambert, Standard], number(m.bump_scale)),
            "specular": of(&[Phong], color(&m.specular)),
            "shininess": of(&[Phong], number(m.shininess)),
            "roughness": of(&[Standard], number(m.roughness)),
            "metalness": of(&[Standard], number(m.metalness)),
            "maps": maps.map(|map| self.describe(map.as_ref())),
        });
        if let Some(map) = &m.displacement_map {
            out["displacement"] = json!({
                "map": self.describe(Some(map)),
                "scale": number(m.displacement_scale),
                "bias": number(m.displacement_bias),
            });
        }
        out
    }
}
