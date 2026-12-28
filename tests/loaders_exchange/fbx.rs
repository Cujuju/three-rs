//! `FBXLoader`: `cases/fbx.mjs`.

use serde_json::{json, Map, Value};
use three_rs::core::ObjectRef;
use three_rs::loaders::{Fbx, FbxImage, FbxLoader};

use crate::check;
use crate::describe::{clip, materials, numbers, object};
use crate::materials::Requests;
use crate::nodes::{light, skin as describe_skin};

fn details(node: &ObjectRef, fbx: &Fbx, requests: &Requests) -> Value {
    let o = node.borrow();
    let user_data = ["originalName", "unitScaleFactor"].map(|key| o.user_data.get(key));
    let mut out = json!({
        "userData": user_data,
        "matrixWorld": numbers(&o.matrix_world.elements),
    });
    if let Some(c) = fbx
        .cameras
        .iter()
        .find(|c| ObjectRef::ptr_eq(&c.node, node))
    {
        out["camera"] = numbers(&[c.fov, c.aspect, c.near, c.far]);
    }
    if let Some(light) = light(&o) {
        out["light"] = light;
    }
    if o.geometry().is_some() {
        out["materials"] = materials(&o).map(|m| requests.material(m)).collect();
    }
    let dictionary = o
        .skinned_mesh()
        .map(|m| &m.morph_target_dictionary)
        .or_else(|| o.mesh().map(|m| &m.morph_target_dictionary));
    if let Some(entries) = dictionary.filter(|d| !d.is_empty()) {
        let dictionary: Map<_, _> = entries.iter().map(|(n, i)| (n.clone(), json!(i))).collect();
        out["morphTargets"] = dictionary.into();
    }
    if let Some(skin) = o.skinned_mesh() {
        out["skin"] = describe_skin(skin);
    }
    out
}

#[test]
fn fbx() {
    check("fbx", |bytes, options, _| {
        let requests = Requests::default();
        let mut loader = FbxLoader::new();
        loader.trim_animation_clips = options["trimAnimationClips"] == true;
        let recorder = requests.clone();
        loader.set_texture_loader(move |image| {
            Ok(match image {
                FbxImage::File(url) => recorder.texture(json!(url)),
                FbxImage::Embedded { mime_type, bytes } => recorder.embedded(bytes, mime_type),
            })
        });
        let fbx = loader.parse(bytes, "base/")?;
        let mut nodes = Vec::new();
        fbx.scene
            .traverse(&mut |node| nodes.push(details(node, &fbx, &requests)));
        Ok(json!({
            "scene": object(&fbx.scene),
            "nodes": nodes,
            "animations": fbx.animations.iter().map(clip).collect::<Vec<_>>(),
        }))
    });
}
