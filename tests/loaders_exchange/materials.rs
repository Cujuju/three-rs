//! The Rust half of `tests/exchange/materials.mjs`.

use serde_json::{json, Value};
use three_rs::core::ObjectRef;
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};
use three_rs::math::ColorSpace;
use three_rs::textures::{MinFilter, Texture, TextureFilter, Wrapping};

use crate::describe::{materials, number, numbers};

fn texture(texture: &Texture) -> Value {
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
        "transform": numbers(&[t.offset.x, t.offset.y, t.repeat.x, t.repeat.y]),
        "wrap": [wrap(t.wrap_s), wrap(t.wrap_t)],
        "filters": [mag, min],
        "mipmaps": t.generate_mipmaps,
        "srgb": t.color_space == ColorSpace::Srgb,
    })
}

/// `material( m )`.
fn material(m: &MeshBasicNodeMaterial) -> Value {
    let kind = match m.kind {
        MaterialKind::Phong => "MeshPhongMaterial",
        MaterialKind::Standard => "MeshStandardMaterial",
        other => panic!("no loader here makes a {other:?}"),
    };
    let of = |kind, value| (m.kind == kind).then(|| number(value));
    json!({
        "type": kind,
        "color": numbers(&[m.color.r, m.color.g, m.color.b]),
        "opacity": number(m.opacity),
        "transparent": m.transparent,
        "vertexColors": m.vertex_colors,
        "flatShading": m.flat_shading,
        "shininess": of(MaterialKind::Phong, m.shininess),
        "roughness": of(MaterialKind::Standard, m.roughness),
        "metalness": of(MaterialKind::Standard, m.metalness),
        "map": m.map.as_ref().map(texture),
    })
}

/// The materials of every mesh.
pub fn all_materials(scene: &ObjectRef) -> Vec<Value> {
    let mut out = Vec::new();
    scene.traverse(&mut |node| out.extend(materials(&node.borrow()).map(material)));
    out
}
