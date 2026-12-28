//! One test per format: what its loader returns, as `tests/exchange/cases`
//! records it.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::addons::volume::{Volume, VolumeAxis, VolumeData};
use three_rs::animation::{AnimationMixer, SceneResolver};
use three_rs::loaders::{
    build_data_3d_texture, build_mesh, BvhLoader, DracoLoader, GCodeLoader, KsplatLoader, Loader,
    Md2Loader, MddLoader, NrrdLoader, PdbLoader, SplatLoader, SpzLoader, TdsLoader, UsdLoader,
    VoxLoader,
};
use three_rs::materials::{Blending, MeshBasicNodeMaterial, Side};
use three_rs::math::Color;
use three_rs::textures::Texture;

use crate::describe::{array, attribute, clip, geometry, materials, number, numbers, object};
use crate::{check, text};

#[test]
fn bvh() {
    check("bvh", |bytes, options, _| {
        let on = |name: &str| options[name].as_bool().unwrap_or(true);
        let mut loader = BvhLoader::new();
        loader.animate_bone_positions = on("animateBonePositions");
        loader.animate_bone_rotations = on("animateBoneRotations");
        let bvh = loader.parse(text(bytes))?;
        let bones = &bvh.skeleton.bones;
        let mut want = json!({
            "bones": bones.iter().map(|b| b.borrow().name.clone()).collect::<Vec<_>>(),
            "root": object(&bones[0]),
            "clip": clip(&bvh.clip),
        });

        // Match the BVH oracle's rounding of near-cancelling rotation terms.
        for (i, track) in bvh.clip.tracks.iter().enumerate() {
            if track.value_type().value_type_name() == "quaternion" {
                let rounded: Vec<_> = track
                    .values
                    .iter()
                    .map(|v| ((v / crate::TOLERANCE).round() * crate::TOLERANCE) as f32)
                    .collect();
                want["clip"]["tracks"][i]["values"] = array(&rounded);
            }
        }

        let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(bones[0].clone())));
        let action = mixer.clip_action(&bvh.clip, None, None);
        mixer.play(action);
        let mut poses = Vec::new();
        for step in [0.01, 0.0405] {
            mixer.update(step);
            let pose = bones.iter().map(|bone| {
                let bone = bone.borrow();
                let (p, q) = (bone.position, bone.quaternion);
                json!([numbers(&[p.x, p.y, p.z]), numbers(&[q.x, q.y, q.z, q.w])])
            });
            poses.push(pose.collect::<Vec<_>>());
        }
        want["poses"] = json!(poses);
        Ok(want)
    });
}

#[test]
fn mdd() {
    check("mdd", |bytes, _, _| {
        let mdd = MddLoader::new().parse(bytes)?;
        let targets = mdd.morph_targets.iter();
        Ok(json!({
            "clip": clip(&mdd.clip),
            "morphTargets": targets
                .map(|a| json!({ "name": a.name, "attribute": attribute(a) }))
                .collect::<Vec<_>>(),
        }))
    });
}

#[test]
fn md2() {
    check("md2", |bytes, _, _| {
        let md2 = Md2Loader::new().parse(bytes)?;
        for key in ["position", "normal"] {
            let targets = md2.geometry.get_morph_attribute(key).unwrap();
            assert!(
                targets.iter().map(|a| &a.name).eq(&md2.morph_target_names),
                "{key} frame names"
            );
        }
        Ok(json!({
            "geometry": geometry(&md2.geometry),
            "animations": md2.animations.iter().map(clip).collect::<Vec<_>>(),
            "morphTargetNames": md2.morph_target_names,
        }))
    });
}

#[test]
fn gcode() {
    check("gcode", |bytes, options, _| {
        let mut loader = GCodeLoader::new();
        loader.split_layer = options["splitLayer"] == true;
        Ok(object(&loader.parse(text(bytes))))
    });
}

#[test]
fn pdb() {
    check("pdb", |bytes, _, _| {
        let pdb = PdbLoader::new().parse(text(bytes))?;
        let atoms = pdb.atoms.iter().map(|atom| {
            json!({
                "position": numbers(&atom.position),
                "color": atom.color,
                "element": atom.element,
            })
        });
        Ok(json!({
            "geometryAtoms": geometry(&pdb.geometry_atoms),
            "geometryBonds": geometry(&pdb.geometry_bonds),
            "atoms": atoms.collect::<Vec<_>>(),
        }))
    });
}

#[test]
fn vox() {
    check("vox", |bytes, _, _| {
        let vox = VoxLoader::new().parse(bytes)?;
        let mut chunks = Vec::new();
        for chunk in &vox.chunks {
            let texture = build_data_3d_texture(chunk)?;
            let texture = texture.borrow();
            chunks.push(json!({
                "size": chunk.size,
                "data": array(&chunk.data),
                "palette": array(&chunk.palette),
                "mesh": object(&build_mesh(chunk)?),
                "texture": {
                    "size": [texture.width, texture.height, texture.depth],
                    "data": array(texture.data.as_ref().unwrap()),
                },
            }));
        }
        Ok(json!({ "chunks": chunks, "scene": vox.scene.as_ref().map(object) }))
    });
}

fn volume_data(data: &VolumeData) -> (&'static str, Value) {
    match data {
        VolumeData::U8(v) => ("Uint8Array", array(v)),
        VolumeData::I8(v) => ("Int8Array", array(v)),
        VolumeData::U16(v) => ("Uint16Array", array(v)),
        VolumeData::I16(v) => ("Int16Array", array(v)),
        VolumeData::U32(v) => ("Uint32Array", array(v)),
        VolumeData::I32(v) => ("Int32Array", array(v)),
        VolumeData::F32(v) => ("Float32Array", array(v)),
        VolumeData::F64(v) => ("Float64Array", array(v)),
    }
}

/// The corners and centre of the plane at `at`; null where three throws.
fn plane(volume: &Volume, axis: VolumeAxis, at: f64) -> Value {
    let Ok(plane) = volume.extract_perpendicular_plane(axis, at) else {
        return Value::Null;
    };
    let (w, h) = (plane.i_length, plane.j_length);
    let access = [(0, 0), (w - 1, 0), (0, h - 1), (w / 2, h / 2)];
    json!({
        "lengths": [w, h],
        "size": numbers(&[plane.plane_width, plane.plane_height]),
        "matrix": numbers(&plane.matrix.elements),
        "access": access.map(|(i, j)| plane.slice_access(i, j)),
    })
}

#[test]
fn nrrd() {
    check("nrrd", |bytes, options, _| {
        let mut loader = NrrdLoader::new();
        loader.set_segmentation(options["segmentation"] == true);
        let nrrd = loader.parse(bytes)?;
        let (v, header) = (&nrrd.volume, &nrrd.header);
        let (data_type, data) = volume_data(&v.data);

        let mut planes = json!({});
        let axes = [
            (VolumeAxis::X, "x"),
            (VolumeAxis::Y, "y"),
            (VolumeAxis::Z, "z"),
        ];
        for (i, (axis, name)) in axes.into_iter().enumerate() {
            for at in [0.0, (v.ras_dimensions[i] / 2.0).floor()] {
                planes[format!("{name} {at}")] = plane(v, axis, at);
            }
        }
        let axis_order = v
            .axis_order
            .map(|axis| axes.iter().find(|a| a.0 == axis).unwrap().1);
        Ok(json!({
            "type": data_type,
            "data": data,
            "dimensions": [v.x_length, v.y_length, v.z_length],
            "axisOrder": axis_order.concat(),
            "spacing": numbers(&v.spacing),
            "matrix": numbers(&v.matrix.elements),
            "inverseMatrix": numbers(&v.inverse_matrix.elements),
            "RASDimensions": numbers(&v.ras_dimensions),
            "window": numbers(&[v.window_low, v.window_high, v.lower_threshold, v.upper_threshold]),
            "segmentation": v.segmentation,
            "header": {
                "type": header.data_type,
                "sizes": numbers(&header.sizes),
                "vectors": header.vectors.iter().map(|v| numbers(v)).collect::<Vec<_>>(),
                "space": header.space,
                "origin": header.space_origin,
                "dim": number(header.dim.unwrap_or(f64::NAN)),
            },
            "planes": planes,
            "reverseAccess": v.reverse_access(17),
        }))
    });
}

#[test]
fn splat() {
    check("splat", |bytes, _, _| {
        Ok(geometry(&SplatLoader::new().parse(bytes)?))
    });
}

#[test]
fn ksplat() {
    check("ksplat", |bytes, _, _| {
        Ok(geometry(&KsplatLoader::new().parse(bytes)?))
    });
}

#[test]
fn spz() {
    check("spz", |bytes, _, _| {
        Ok(geometry(&SpzLoader::new().parse(bytes)?))
    });
}

fn phong_material(m: &MeshBasicNodeMaterial) -> Value {
    let rgb = |c: Color| numbers(&[c.r, c.g, c.b]);
    let map = |texture: &Option<Texture>| {
        texture.as_ref().map(|texture| {
            let t = texture.borrow();
            numbers(&[t.offset.x, t.offset.y, t.repeat.x, t.repeat.y])
        })
    };
    json!({
        "name": m.name,
        "color": rgb(m.color),
        "specular": rgb(m.specular),
        "shininess": number(m.shininess),
        "opacity": number(m.opacity),
        "transparent": m.transparent,
        "wireframe": m.wireframe,
        "doubleSide": m.side == Side::Double,
        "additive": m.blending == Blending::Additive,
        "maps": [map(&m.map), map(&m.bump_map), map(&m.alpha_map), map(&m.specular_map)],
    })
}

#[test]
fn tds() {
    check("tds", |bytes, options, _| {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let mut loader = TdsLoader::new();
        if let Some(path) = options["resourcePath"].as_str() {
            loader = loader.set_resource_path(path);
        }
        let requested = requests.clone();
        loader.set_texture_loader(move |url| {
            requested.borrow_mut().push(url.to_string());
            Ok(Texture::new(1, 1, Some(vec![0; 4])))
        });
        let group = loader.parse(bytes, "base/")?;
        let mut want = object(&group);
        for (child, want) in group
            .children()
            .iter()
            .zip(want["children"].as_array_mut().unwrap())
        {
            let child = child.borrow();
            want["rotation"] = numbers(&child.rotation.to_array());
            want["materials"] = materials(&child).map(phong_material).collect();
        }
        let requests = requests.borrow();
        Ok(json!({ "group": want, "requests": *requests }))
    });
}

#[test]
fn drc() {
    check("drc", |bytes, _, _| {
        Ok(geometry(&DracoLoader::new().parse(bytes)?))
    });
}

#[test]
fn usd() {
    check("usd", |bytes, _, _| {
        let usd = UsdLoader::new().parse(bytes, "")?;
        Ok(json!({
            "scene": object(&usd.scene),
            "perspective": usd.cameras.iter().map(|c| [c.fov, c.aspect, c.near, c.far]).collect::<Vec<_>>(),
            "orthographic": usd.orthographic_cameras.iter().map(|c| [c.left, c.right, c.top, c.bottom, c.near, c.far]).collect::<Vec<_>>(),
            "animations": usd.animations.iter().map(clip).collect::<Vec<_>>(),
        }))
    });
}
