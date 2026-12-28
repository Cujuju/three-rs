//! `ColladaLoader` and `KMZLoader`: `cases/collada.mjs` and `cases/kmz.mjs`.

use std::collections::HashMap;

use serde_json::{json, Value};
use three_rs::animation::{InterpolationMode, KeyframeTrack};
use three_rs::core::ObjectRef;
use three_rs::loaders::{Collada, ColladaJointType, ColladaLoader, KmzLoader};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial, Side};

use crate::check;
use crate::describe::{array, materials, number, numbers, object};
use crate::materials::Requests;
use crate::nodes::{light, skin};

fn track(t: &KeyframeTrack, names: &HashMap<String, usize>) -> Value {
    let f32s = |values: &[f64]| array(&values.iter().map(|&v| v as f32).collect::<Vec<_>>());
    let (node, property) = t.name.split_once('.').unwrap();
    let is_bezier = t.get_interpolation() == InterpolationMode::Bezier;
    let tangents = is_bezier.then(|| {
        let incoming = t.bezier_handles.iter().flat_map(|h| h.incoming);
        let outgoing = t.bezier_handles.iter().flat_map(|h| h.outgoing);
        [incoming.collect(), outgoing.collect()].map(|list: Vec<f64>| f32s(&list))
    });
    json!({
        "name": format!("{}.{property}", names[node]),
        "type": t.value_type().value_type_name(),
        "times": f32s(&t.times),
        "values": f32s(&t.values),
        "interpolation": t.get_interpolation().as_number(),
        "tangents": tangents,
    })
}

fn material(m: &MeshBasicNodeMaterial, requests: &Requests) -> Value {
    let mut out = requests.material(m);
    let scale = m.normal_scale;
    let has_normal_map = m.kind != MaterialKind::Basic;
    out["side"] = json!(match m.side {
        Side::Front => 0,
        Side::Back => 1,
        Side::Double => 2,
    });
    out["lightMap"] = json!(m.light_map.is_some());
    out["normalScale"] = has_normal_map.then(|| numbers(&[scale.x, scale.y])).into();
    out
}

fn details(node: &ObjectRef, collada: &Collada, requests: &Requests) -> Value {
    let o = node.borrow();
    let mut out = json!({ "matrix": numbers(&o.matrix.elements) });
    if let Some(axis) = o.user_data.get("rotationAxis") {
        let axis = ["x", "y", "z"].map(|name| axis[name].as_f64().unwrap());
        out["rotationAxis"] = numbers(&axis);
    }
    let mut perspective = collada.cameras.iter();
    if let Some(c) = perspective.find(|c| ObjectRef::ptr_eq(&c.node, node)) {
        out["camera"] = numbers(&[c.fov, c.aspect, c.near, c.far]);
    }
    let mut orthographic = collada.orthographic_cameras.iter();
    if let Some(c) = orthographic.find(|c| ObjectRef::ptr_eq(&c.node, node)) {
        out["camera"] = numbers(&[c.left, c.right, c.top, c.bottom, c.near, c.far]);
    }
    if let Some(light) = light(&o) {
        out["light"] = light;
    }
    if o.geometry().is_some() {
        out["materials"] = materials(&o).map(|m| material(m, requests)).collect();
    }
    if let Some(mesh) = o.skinned_mesh() {
        out["skin"] = skin(mesh);
    }
    out
}

/// `describe( collada, joints )`.
fn describe(mut collada: Collada, joints: &Value, requests: &Requests) -> Value {
    let mut objects = Vec::new();
    collada
        .scene
        .traverse(&mut |node| objects.push(node.clone()));
    let id = |node: &ObjectRef| format!("__three_rs_node_id_{}", node.borrow().id);
    let names = objects.iter().enumerate().map(|(i, node)| (id(node), i));
    let names: HashMap<_, _> = names.collect();
    let clips = collada.animations.iter().map(|clip| {
        let tracks = clip.tracks.iter().map(|t| track(t, &names));
        json!({
            "name": clip.name,
            "duration": number(clip.duration),
            "tracks": tracks.collect::<Vec<_>>(),
        })
    });
    let mut out = json!({
        "scene": object(&collada.scene),
        "nodes": objects.iter().map(|node| details(node, &collada, requests)).collect::<Vec<_>>(),
        "animations": clips.collect::<Vec<_>>(),
    });
    let Some(kinematics) = &mut collada.kinematics else {
        return out;
    };
    let described = kinematics.joints().map(|(index, joint)| {
        json!({
            "index": index,
            "sid": joint.sid,
            "name": joint.name,
            "axis": numbers(&joint.axis.to_array()),
            "limits": numbers(&[joint.min, joint.max]),
            "type": match joint.joint_type {
                ColladaJointType::Revolute => "revolute",
                ColladaJointType::Prismatic => "prismatic",
            },
            "static": joint.is_static,
            "middle": number(joint.middle_position),
        })
    });
    out["joints"] = described.collect();
    let mut poses = Vec::new();
    for (index, values) in joints.as_object().into_iter().flatten() {
        for value in values.as_array().unwrap() {
            kinematics.set_joint_value(index, value.as_f64().unwrap());
            let matrices = objects.iter().map(|o| numbers(&o.borrow().matrix.elements));
            poses.push(json!({
                "value": number(kinematics.joint_value(index).unwrap_or(f64::NAN)),
                "poses": matrices.collect::<Vec<_>>(),
            }));
        }
    }
    out["poses"] = poses.into();
    out
}

#[test]
fn collada() {
    check("collada", |bytes, options, _| {
        let requests = Requests::default();
        let recorder = requests.clone();
        let mut loader = ColladaLoader::new();
        loader.set_texture_loader(move |url| Ok(recorder.texture(json!(url))));
        let collada = loader.parse(std::str::from_utf8(bytes).unwrap(), "base/")?;
        Ok(describe(collada, &options["joints"], &requests))
    });
}

#[test]
fn kmz() {
    check("kmz", |bytes, _, _| {
        let requests = Requests::default();
        let recorder = requests.clone();
        let mut loader = KmzLoader::new();
        loader.set_texture_loader(move |url, bytes| {
            Ok(match bytes {
                Some(bytes) => recorder.embedded(bytes, "application/octet-stream"),
                None => recorder.texture(json!(url)),
            })
        });
        Ok(describe(loader.parse(bytes)?, &Value::Null, &requests))
    });
}
