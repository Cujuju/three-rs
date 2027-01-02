//! The Rust half of `tests/exchange/nodes.mjs`.

use serde_json::{json, Value};
use three_rs::core::Object3D;
use three_rs::lights::LightKind;
use three_rs::objects::SkinnedMesh;

use crate::describe::{number, numbers};

/// `light( o )`; `None` for another object.
pub fn light(o: &Object3D) -> Option<Value> {
    let l = o.light()?;
    let c = &l.light.color;
    let mut out = json!({
        "color": numbers(&[c.r, c.g, c.b]),
        "intensity": number(l.light.intensity),
        "castShadow": o.cast_shadow,
    });
    if matches!(l.kind, LightKind::Point | LightKind::Spot) {
        out["distance"] = number(l.distance);
        out["decay"] = number(l.decay);
    }
    if l.kind == LightKind::Spot {
        out["angle"] = number(l.angle);
        out["penumbra"] = number(l.penumbra);
    }
    if let Some(target) = &l.target {
        let p = target.borrow().position;
        out["target"] = numbers(&[p.x, p.y, p.z]);
    }
    Some(out)
}

/// `skin( o )`.
pub fn skin(skin: &SkinnedMesh) -> Value {
    let skeleton = skin.skeleton.as_ref().expect("the skin is bound").borrow();
    let names = skeleton.bones.iter().map(|b| b.borrow().name.clone());
    let inverses = skeleton.bone_inverses.iter();
    json!({
        "bindMatrix": numbers(&skin.bind_matrix.elements),
        "bones": names.collect::<Vec<_>>(),
        "boneInverses": inverses.map(|m| numbers(&m.elements)).collect::<Vec<_>>(),
    })
}
