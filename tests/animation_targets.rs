//! `PropertyBinding`, `SkeletonUtils`, `MorphAnimMesh` and `MorphBlendMesh`
//! against three.js' own, run under node by
//! `tools/animation_targets_reference.mjs`. The objects and scenarios are
//! spelled out there and again here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::OnceLock;

use serde_json::{json, Value};
use three_rs::addons::morph_anim_mesh::MorphAnimMesh;
use three_rs::addons::morph_blend_mesh::MorphBlendMesh;
use three_rs::addons::skeleton_utils::{self, RetargetOptions};
use three_rs::animation::property_binding::parse_track_name;
use three_rs::animation::{
    AnimationClip, AnimationMixer, BindingTarget, KeyframeTrack, SceneResolver, TargetResolver,
};
use three_rs::core::{BufferGeometry, Object3D, ObjectRef};
use three_rs::geometries::box_geometry_default;
use three_rs::lights::{
    DirectionalLight, HemisphereLight, IESSpotLight, LightProbe, PointLight, ProjectorLight,
    RectAreaLight, SpotLight,
};
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::math::{Color, Matrix4, Quaternion, SphericalHarmonics3, Vector3};
use three_rs::objects::{Bone, Mesh, Skeleton, SkinnedMesh, Sprite};
use three_rs::textures::Texture;
use three_rs::Error;

/// Three.js stores track samples as `f32`; everything else is `f64`.
const TOLERANCE: f64 = 1e-6;

/// An influence is a time between two keys, over the 0.1 s between them, and
/// played several times faster: rounding a key to `f32` shows that much more.
const INFLUENCE_TOLERANCE: f64 = 1e-5;

// The objects of the reference script.

fn morph_geometry(names: &[&str]) -> Rc<BufferGeometry> {
    let mut geometry = box_geometry_default();
    let position = geometry.get_attribute("position").unwrap().clone();
    let targets = names
        .iter()
        .map(|name| {
            let mut attribute = position.clone();
            attribute.name = name.to_string();
            attribute
        })
        .collect();
    geometry.set_morph_attribute("position", targets);
    Rc::new(geometry)
}

fn skinned(names: &[&str], y: f64) -> ObjectRef {
    let bones: Vec<ObjectRef> = names.iter().map(|name| Bone::named(name)).collect();
    for bone in &bones {
        bone.borrow_mut().position = Vector3::new(0.0, y, 0.0);
    }
    for pair in bones.windows(2) {
        pair[0].add(&pair[1]);
    }
    let geometry = Rc::new(box_geometry_default());
    let mesh = SkinnedMesh::new(geometry, MeshBasicNodeMaterial::new());
    mesh.add(&bones[0]);
    mesh.update_matrix_world(true);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(bones, None)));
    SkinnedMesh::bind(&mesh, skeleton, None);
    mesh
}

fn mapped_mesh() -> ObjectRef {
    let mut material = MeshBasicNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
    material.map = Some(Texture::new(1, 1, None));
    material.shadow_side = Some(Side::Front);
    let mesh = Mesh::new(morph_geometry(&["smile", ""]), material);
    let child = Object3D::new_node();
    child.borrow_mut().name = "child".into();
    mesh.add(&child);
    mesh
}

fn object(kind: &str) -> ObjectRef {
    let white = Color::new(1.0, 1.0, 1.0);
    match kind {
        "mesh" => mapped_mesh(),
        "materials" => Mesh::with_materials(
            Rc::new(box_geometry_default()),
            vec![MeshBasicNodeMaterial::new(), MeshBasicNodeMaterial::new()],
        ),
        "skinned" => skinned(&["hip", "spine", "head"], 1.0),
        "ies" => IESSpotLight::new(white, 2.0),
        "projector" => {
            let light = ProjectorLight::new(white, 2.0);
            light.borrow_mut().light_mut().unwrap().aspect = Some(1.0);
            light
        }
        "spot" => SpotLight::new(white, 2.0),
        "point" => PointLight::new(white, 2.0, 0.0),
        "hemisphere" => HemisphereLight::new(white, Color::new(0.0, 0.0, 0.0), 1.0),
        "rectArea" => RectAreaLight::new(white, 2.0, 4.0, 5.0),
        "probe" => LightProbe::new(SphericalHarmonics3::default(), 1.0),
        "sprite" => Sprite::new(None),
        _ => unreachable!("no object {kind}"),
    }
}

/// `( object, track name, value )`, each bound and written once.
fn binding_cases() -> Vec<(&'static str, &'static str, Vec<f64>)> {
    let sh: Vec<f64> = (0..27).map(f64::from).collect();
    vec![
        ("mesh", ".position", vec![1.0, 2.0, 3.0]),
        ("mesh", ".position[y]", vec![4.0]),
        ("mesh", ".quaternion", vec![0.0, 0.6, 0.0, 0.8]),
        ("mesh", ".quaternion[x]", vec![0.5]),
        ("mesh", ".rotation[y]", vec![0.5]),
        ("mesh", ".rotation[w]", vec![0.5]),
        ("mesh", ".scale[z]", vec![2.0]),
        ("mesh", ".visible", vec![0.0]),
        ("mesh", ".castShadow", vec![1.0]),
        ("mesh", ".renderOrder", vec![7.0]),
        ("mesh", ".count", vec![3.0]),
        ("skinned", ".count", vec![3.0]),
        ("mesh", ".noSuchProperty", vec![1.0]),
        ("mesh", ".intensity", vec![1.0]),
        ("mesh", "child.position", vec![1.0, 2.0, 3.0]),
        ("mesh", "nobody.position", vec![1.0, 2.0, 3.0]),
        ("mesh", ".children[0].position[x]", vec![3.0]),
        ("mesh", ".children[4].position[x]", vec![3.0]),
        ("mesh", ".morphTargetInfluences", vec![0.25, 0.75]),
        ("mesh", ".morphTargetInfluences[smile]", vec![0.25]),
        ("mesh", ".morphTargetInfluences[1]", vec![0.25]),
        ("mesh", ".material.opacity", vec![0.5]),
        ("mesh", ".material[opacity]", vec![0.5]),
        ("mesh", ".material.color", vec![0.1, 0.2, 0.3]),
        ("mesh", ".material.color[g]", vec![0.2]),
        ("mesh", ".material.emissiveIntensity", vec![3.0]),
        ("mesh", ".material.roughness", vec![0.3]),
        ("mesh", ".material.metalness", vec![0.3]),
        ("mesh", ".material.displacementScale", vec![2.0]),
        ("mesh", ".material.displacementBias", vec![-0.25]),
        ("mesh", ".material.dispersion", vec![0.3]),
        ("mesh", ".material.normalMapType", vec![1.0]),
        ("mesh", ".material.shadowSide", vec![2.0]),
        ("materials", ".material[0].combine", vec![2.0]),
        ("mesh", ".material.ior", vec![1.2]),
        ("mesh", ".material.clearcoat", vec![0.3]),
        ("mesh", ".material.transmission", vec![0.3]),
        ("mesh", ".material.sheenColor", vec![0.1, 0.2, 0.3]),
        ("mesh", ".material.normalScale[x]", vec![0.3]),
        (
            "mesh",
            ".material.iridescenceThicknessRange",
            vec![5.0, 6.0],
        ),
        ("mesh", ".material.iridescenceThicknessRange[1]", vec![6.0]),
        ("mesh", ".material.reflectivity", vec![1.0]),
        ("mesh", ".material.retroreflectivity", vec![0.5]),
        ("mesh", ".material.transparent", vec![1.0]),
        ("mesh", ".material.side", vec![2.0]),
        ("mesh", ".material.depthFunc", vec![6.0]),
        ("mesh", ".material.blending", vec![2.0]),
        ("mesh", ".material.blendSrc", vec![208.0]),
        ("mesh", ".material.stencilZPass", vec![34055.0]),
        ("mesh", ".material.noSuchProperty", vec![1.0]),
        ("mesh", ".material[0].opacity", vec![1.0]),
        ("mesh", ".materials[0].opacity", vec![1.0]),
        ("mesh", ".map.offset", vec![0.25, 0.5]),
        ("mesh", ".map.repeat[x]", vec![3.0]),
        ("mesh", ".map.rotation", vec![0.5]),
        ("mesh", ".map.wrapS", vec![1000.0]),
        ("mesh", ".map.channel", vec![1.0]),
        ("mesh", ".map.mipmapsAutoUpdate", vec![0.0]),
        ("mesh", ".map.minFilter", vec![1003.0]),
        ("mesh", ".bones[hip].position", vec![1.0, 2.0, 3.0]),
        ("materials", ".material[1].opacity", vec![0.5]),
        ("materials", ".material[2].opacity", vec![0.5]),
        ("materials", ".material.opacity", vec![0.5]),
        ("skinned", ".bones[spine].position", vec![1.0, 2.0, 3.0]),
        ("skinned", ".bones[1].quaternion", vec![0.0, 0.6, 0.0, 0.8]),
        ("skinned", ".bones[7].quaternion", vec![0.0, 0.6, 0.0, 0.8]),
        ("skinned", "head.scale", vec![1.0, 2.0, 3.0]),
        ("skinned", ".map.offset", vec![1.0, 2.0]),
        ("spot", ".intensity", vec![3.0]),
        ("spot", ".color", vec![0.1, 0.2, 0.3]),
        ("spot", ".angle", vec![0.3]),
        ("spot", ".penumbra", vec![0.3]),
        ("spot", ".distance", vec![30.0]),
        ("spot", ".power", vec![30.0]),
        ("ies", ".power", vec![30.0]),
        ("ies", ".angle", vec![0.3]),
        ("ies", ".distance", vec![30.0]),
        ("projector", ".power", vec![30.0]),
        ("projector", ".penumbra", vec![0.3]),
        ("projector", ".decay", vec![1.0]),
        ("projector", ".aspect", vec![2.0]),
        ("spot", ".width", vec![30.0]),
        ("point", ".decay", vec![1.0]),
        ("point", ".power", vec![30.0]),
        ("point", ".angle", vec![30.0]),
        ("hemisphere", ".groundColor", vec![0.1, 0.2, 0.3]),
        ("rectArea", ".width", vec![3.0]),
        ("rectArea", ".power", vec![30.0]),
        ("probe", ".sh", sh),
        ("sprite", ".center", vec![0.25, 0.75]),
        ("sprite", ".material.rotation", vec![0.25]),
    ]
}

/// The reference script's output, run once for the tests that share it.
fn reference() -> Option<&'static Value> {
    static REFERENCE: OnceLock<Option<Value>> = OnceLock::new();
    REFERENCE.get_or_init(run_reference).as_ref()
}

/// Runs the reference script, or says why it cannot. Under `CI` a missing
/// checkout or node is a failure; locally it is a skip.
fn run_reference() -> Option<Value> {
    let skip = |reason: String| {
        assert!(std::env::var_os("CI").is_none(), "cannot run: {reason}");
        eprintln!("not comparing with three.js: {reason}");
        None
    };
    let three = three_rs::testing::three_js_dir();
    if !three.join("build/three.module.js").exists() {
        return skip(format!("no checkout at {}", three.display()));
    }
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/animation_targets_reference.mjs");
    let mut child = match Command::new("node")
        .arg(script)
        .arg(&three)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return skip(format!("node: {error}")),
    };
    let bindings: Vec<Value> = binding_cases()
        .into_iter()
        .map(|(object, path, values)| json!({ "object": object, "path": path, "values": values }))
        .collect();
    let input = json!({ "bindings": bindings }).to_string();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "the reference script failed");
    Some(serde_json::from_slice(&output.stdout).unwrap())
}

fn floats(value: &Value) -> Vec<f64> {
    match value {
        Value::Array(values) => values.iter().flat_map(floats).collect(),
        value => vec![value.as_f64().unwrap_or(f64::NAN)],
    }
}

#[track_caller]
fn assert_close(what: &str, actual: &[f64], expected: &Value) {
    assert_within(TOLERANCE, what, actual, expected);
}

#[track_caller]
fn assert_within(tolerance: f64, what: &str, actual: &[f64], expected: &Value) {
    let expected = floats(expected);
    let close = actual.len() == expected.len()
        && actual
            .iter()
            .zip(&expected)
            .all(|(a, b)| (a - b).abs() <= tolerance);
    assert!(
        close,
        "{what}:\n  port     {actual:?}\n  three.js {expected:?}"
    );
}

fn resolve(root: &ObjectRef, path: &str) -> Option<Box<dyn BindingTarget>> {
    SceneResolver::new(root.clone()).resolve(&parse_track_name(path).unwrap())
}

fn read(target: &dyn BindingTarget) -> Vec<f64> {
    let mut buffer = vec![0.0; target.value_size()];
    target.get_value(&mut buffer, 0);
    buffer
}

fn check_bindings(reference: &Value) {
    for ((kind, path, values), expected) in binding_cases()
        .into_iter()
        .zip(reference.as_array().unwrap())
    {
        let what = format!("{kind} {path}");
        let root = object(kind);
        let target = resolve(&root, path);
        // three.js binds an element that is not there (`.rotation[w]`), reads
        // `undefined` and writes a stray JavaScript property.
        let absent = expected.is_null() || expected["before"] == json!([null]);
        assert_eq!(target.is_none(), absent, "{what} binds");
        let Some(mut target) = target else { continue };

        assert_close(
            &format!("{what} before"),
            &read(&*target),
            &expected["before"],
        );
        target.set_value(&values, 0);
        assert_close(
            &format!("{what} after"),
            &read(&*target),
            &expected["after"],
        );

        let node = root.borrow();
        assert_close(&what, &node.rotation.to_array(), &expected["rotation"]);
        assert_close(&what, &node.quaternion.to_array(), &expected["quaternion"]);
        if !expected["uv"].is_null() {
            let map = node.material().unwrap().map.as_ref().unwrap();
            assert_close(&what, &map.matrix().to_array(), &expected["uv"]);
        }
    }
}

fn axis(x: f64, y: f64, z: f64, angle: f64) -> Quaternion {
    let mut axis = Vector3::new(x, y, z);
    axis.normalize();
    let mut quaternion = Quaternion::default();
    quaternion.set_from_axis_angle(&axis, angle);
    quaternion
}

fn skeleton_of(mesh: &ObjectRef) -> Rc<RefCell<Skeleton>> {
    let node = mesh.borrow();
    node.skinned_mesh().unwrap().skeleton.clone().unwrap()
}

/// The source and target meshes, and the target's parent to keep it alive.
fn rigs() -> (ObjectRef, ObjectRef, ObjectRef) {
    let source = skinned(&["hip", "spine", "head"], 1.0);
    source.borrow_mut().position = Vector3::new(0.5, 0.0, -0.25);
    source.borrow_mut().scale = Vector3::new(2.0, 2.0, 2.0);
    let target = skinned(&["Pelvis", "Torso", "Skull", "Hat"], 1.5);
    target.borrow_mut().position = Vector3::new(3.0, 1.0, 2.0);
    target
        .borrow_mut()
        .set_rotation_from_quaternion(&axis(0.0, 1.0, 0.0, 0.4));
    let holder = Object3D::new_node();
    holder.borrow_mut().position = Vector3::new(1.0, 2.0, 3.0);
    holder.add(&target);
    holder.update_matrix_world(true);
    source.update_matrix_world(true);
    (source, target, holder)
}

fn names() -> HashMap<String, String> {
    [("Pelvis", "hip"), ("Torso", "spine"), ("Skull", "head")]
        .map(|(target, source)| (target.to_string(), source.to_string()))
        .into()
}

fn options() -> RetargetOptions {
    RetargetOptions {
        names: names(),
        ..Default::default()
    }
}

fn pose_source(source: &ObjectRef) {
    let bones = skeleton_of(source).borrow().bones.clone();
    bones[0].borrow_mut().position = Vector3::new(0.25, 1.5, 0.5);
    let turns = [
        axis(1.0, 0.0, 0.0, 0.5),
        axis(0.0, 1.0, 1.0, -0.7),
        axis(1.0, 2.0, 3.0, 1.1),
    ];
    for (bone, turn) in bones.iter().zip(&turns) {
        bone.borrow_mut().set_rotation_from_quaternion(turn);
    }
}

fn pose_of(target: &ObjectRef) -> Vec<f64> {
    let bones = skeleton_of(target).borrow().bones.clone();
    let mut pose = Vec::new();
    for bone in bones {
        let bone = bone.borrow();
        pose.extend(bone.position.to_array());
        pose.extend(bone.quaternion.to_array());
        pose.extend(bone.scale.to_array());
    }
    pose
}

fn check_retarget(reference: &Value) {
    let mut torso = Matrix4::identity();
    torso.make_rotation_x(0.3);
    let cases = [
        ("defaults", options()),
        (
            "hip",
            RetargetOptions {
                hip_influence: Vector3::new(1.0, 0.5, 0.0),
                hip_position: Some(Vector3::new(0.1, 0.2, 0.3)),
                scale: 0.5,
                ..options()
            },
        ),
        (
            "offsets",
            RetargetOptions {
                local_offsets: [("Torso".to_string(), torso)].into(),
                ..options()
            },
        ),
        (
            "keepNothing",
            RetargetOptions {
                preserve_bone_matrix: false,
                preserve_bone_positions: false,
                ..options()
            },
        ),
        (
            "targetMatrix",
            RetargetOptions {
                use_target_matrix: true,
                ..options()
            },
        ),
        (
            "getBoneName",
            RetargetOptions {
                get_bone_name: Some(Box::new(|bone| names().get(&bone.borrow().name).cloned())),
                hip: "spine".to_string(),
                ..Default::default()
            },
        ),
    ];
    for (name, options) in cases {
        let (source, target, _holder) = rigs();
        pose_source(&source);
        skeleton_utils::retarget(&target, &source, &options).unwrap();
        assert_close(name, &pose_of(&target), &reference[name]);
    }

    let (source, target, _holder) = rigs();
    pose_source(&source);
    skeleton_utils::retarget(&skeleton_of(&target), &skeleton_of(&source), &options()).unwrap();
    assert_close("skeletons", &pose_of(&target), &reference["skeletons"]);
}

fn source_clip() -> AnimationClip {
    let times = vec![0.0, 0.25, 0.5, 0.75, 1.0];
    let positions = times.iter().flat_map(|t| [*t, 1.0 + t * t, -t]).collect();
    let turns = times
        .iter()
        .flat_map(|t| axis(0.0, 0.0, 1.0, *t).to_array())
        .collect();
    let nod = [0.0, 1.0]
        .iter()
        .flat_map(|t| axis(1.0, 0.0, 0.0, *t).to_array())
        .collect();
    AnimationClip::from_tracks(
        "walk",
        vec![
            KeyframeTrack::vector(".bones[hip].position", times.clone(), positions, None).unwrap(),
            KeyframeTrack::quaternion(".bones[hip].quaternion", times, turns, None).unwrap(),
            KeyframeTrack::quaternion(".bones[head].quaternion", vec![0.0, 1.0], nod, None)
                .unwrap(),
        ],
    )
}

fn assert_clip(name: &str, clip: &AnimationClip, expected: &Value) {
    assert_eq!(clip.name, expected["name"], "{name}");
    assert_close(name, &[clip.duration], &expected["duration"]);
    let tracks = expected["tracks"].as_array().unwrap();
    assert_eq!(clip.tracks.len(), tracks.len(), "{name} tracks");
    for (track, expected) in clip.tracks.iter().zip(tracks) {
        assert_eq!(track.name, expected["name"], "{name}");
        let what = format!("{name} {}", track.name);
        assert_close(&what, &track.times, &expected["times"]);
        assert_close(&what, &track.values, &expected["values"]);
    }
}

fn check_retarget_clip(reference: &Value) {
    let cases = [
        ("defaults", options()),
        (
            "firstFrame",
            RetargetOptions {
                use_first_frame_position: true,
                fps: Some(10.0),
                ..options()
            },
        ),
        (
            "trimmed",
            RetargetOptions {
                fps: Some(20.0),
                trim: Some([0.25, 0.75]),
                ..options()
            },
        ),
    ];
    for (name, options) in cases {
        let (source, target, _holder) = rigs();
        let clip =
            skeleton_utils::retarget_clip(&target, &source, &source_clip(), &options).unwrap();
        assert_clip(name, &clip, &reference[name]);
        assert_close(name, &pose_of(&source), &reference[name]["source"]);
    }

    let (source, target, _holder) = rigs();
    let skeleton = skeleton_of(&source);
    let clip =
        skeleton_utils::retarget_clip(&target, &skeleton, &source_clip(), &options()).unwrap();
    assert_clip("skeleton", &clip, &reference["skeleton"]);
    assert_close(
        "skeleton",
        &pose_of(&source),
        &reference["skeleton"]["source"],
    );
}

fn influences(node: &ObjectRef) -> Vec<f64> {
    node.borrow().payload.morph_target_influences()
}

fn check_morph_anim_mesh(reference: &Value) {
    let frames = ["run_1", "run_2", "run_3", "jump_1", "jump_2"];
    let mut mesh = MorphAnimMesh::new(morph_geometry(&frames), MeshBasicNodeMaterial::new());
    let sequence = |name: &str, frames: &[&str]| {
        AnimationClip::create_from_morph_target_sequence(name, frames, 10.0, false).unwrap()
    };
    mesh.animations = vec![
        sequence("run", &frames[..3]),
        sequence("jump", &frames[3..]),
    ];

    let mut steps = reference.as_array().unwrap().iter();
    let mut run = |mesh: &mut MorphAnimMesh, deltas: &[f64]| {
        for delta in deltas {
            mesh.update_animation(*delta);
            assert_within(
                INFLUENCE_TOLERANCE,
                "MorphAnimMesh",
                &influences(mesh.node()),
                steps.next().unwrap(),
            );
        }
    };
    mesh.play_animation("run", 4.0).unwrap();
    run(&mut mesh, &[0.0, 0.05, 0.1, 0.1]);
    mesh.set_direction_backward();
    run(&mut mesh, &[0.07, 0.2]);
    mesh.set_direction_forward();
    mesh.play_animation("jump", 6.0).unwrap();
    run(&mut mesh, &[0.0, 0.03, 0.04]);
    assert!(steps.next().is_none());
}

fn check_morph_blend_mesh(reference: &Value, ranges: &Value) {
    let geometry = morph_geometry(&["walk_01", "walk_02", "walk_03", "", "Jump1", "Jump2"]);
    let mut mesh = MorphBlendMesh::new(geometry, MeshBasicNodeMaterial::new());
    mesh.auto_create_animations(5.0);
    assert_eq!(mesh.first_animation.as_deref(), Some("walk"));
    let ranges = ranges.as_object().unwrap();
    assert_eq!(mesh.animations_map.len(), ranges.len());
    for (name, expected) in ranges {
        let animation = mesh.animation(name).unwrap();
        let actual = [
            animation.start as f64,
            animation.end as f64,
            animation.duration,
        ];
        assert_close(name, &actual, expected);
    }

    let mut steps = reference.as_array().unwrap().iter();
    let mut run = |mesh: &mut MorphBlendMesh, deltas: &[f64]| {
        for delta in deltas {
            mesh.update(*delta);
            assert_close(
                "MorphBlendMesh",
                &influences(mesh.node()),
                steps.next().unwrap(),
            );
        }
    };
    mesh.play_animation("walk");
    mesh.set_animation_weight("walk", 0.8);
    run(&mut mesh, &[0.05, 0.1, 0.1, 0.1, 0.2]);
    mesh.set_animation_direction_backward("walk");
    run(&mut mesh, &[0.1, 0.1, 0.2]);
    mesh.play_animation("Jump");
    mesh.animation_mut("Jump").unwrap().mirrored_loop = true;
    mesh.set_animation_duration("Jump", 0.5);
    run(&mut mesh, &[0.1, 0.3, 0.2, 0.3, 0.1]);
    mesh.stop_animation("walk");
    mesh.set_animation_fps("Jump", 8.0);
    mesh.set_animation_time("Jump", 0.01);
    run(&mut mesh, &[0.02, 0.02]);
    assert!(steps.next().is_none());
}

#[test]
fn bindings_match_three_js() {
    let Some(reference) = reference() else { return };
    check_bindings(&reference["bindings"]);
}

#[test]
fn retarget_match_three_js() {
    let Some(reference) = reference() else { return };
    check_retarget(&reference["retarget"]);
}

#[test]
fn retarget_clip_match_three_js() {
    let Some(reference) = reference() else { return };
    check_retarget_clip(&reference["clips"]);
}

#[test]
fn morph_anim_mesh_match_three_js() {
    let Some(reference) = reference() else { return };
    check_morph_anim_mesh(&reference["morphAnim"]);
}

#[test]
fn morph_blend_mesh_match_three_js() {
    let Some(reference) = reference() else { return };
    check_morph_blend_mesh(&reference["morphBlend"], &reference["morphBlendRanges"]);
}

// What the port decides for itself.

/// A material's version moves only when three.js' cache key would.
#[test]
fn material_tracks_rebuild_the_program_only_when_it_changes() {
    let version_after = |path: &str, values: &[f64]| {
        let mesh = mapped_mesh();
        let before = mesh.borrow().material().unwrap().version;
        let mut target = resolve(&mesh, path).unwrap();
        for value in values {
            target.set_value(&[*value, *value, *value], 0);
        }
        let node = mesh.borrow();
        node.material().unwrap().version - before
    };
    assert_eq!(version_after(".material.opacity", &[0.5, 0.0, 1.0]), 0);
    assert_eq!(version_after(".material.color", &[0.5, 0.0]), 0);
    assert_eq!(version_after(".material.roughness", &[0.5, 0.25]), 0);
    assert_eq!(version_after(".material.clearcoat", &[0.5, 0.25]), 1);
    assert_eq!(version_after(".material.clearcoat", &[0.5, 0.0]), 2);
    assert_eq!(version_after(".material.transparent", &[1.0, 1.0]), 1);
    assert_eq!(version_after(".material.side", &[2.0, 2.0, 1.0]), 2);
    assert_eq!(version_after(".material.visible", &[0.0, 1.0]), 0);
    // An element of the node, not a property of the material.
    assert_eq!(version_after(".material[transparent]", &[1.0]), 0);
    // Its own setter raises the version, however it is written.
    assert_eq!(version_after(".material[clearcoat]", &[0.7, 0.5]), 1);
    // Smooth tracks can overshoot zero between nonnegative keys.
    for path in [".material.clearcoat", ".material[clearcoat]"] {
        assert_eq!(version_after(path, &[-0.1]), 0);
        assert_eq!(version_after(path, &[-0.1, 0.5, -0.1]), 2);
    }
}

/// `Versioning.MatrixWorldNeedsUpdate`, for every write to a node.
#[test]
fn writes_to_a_node_mark_its_world_matrix() {
    for (path, marks) in [
        (".position", true),
        (".morphTargetInfluences[smile]", true),
        (".material[opacity]", true),
        (".material.opacity", false),
    ] {
        let mesh = mapped_mesh();
        mesh.borrow_mut().matrix_world_needs_update = false;
        resolve(&mesh, path).unwrap().set_value(&[1.0; 3], 0);
        assert_eq!(mesh.borrow().matrix_world_needs_update, marks, "{path}");
    }
}

/// Setting a physical material's reflectivity sets its index of refraction.
#[test]
fn physical_reflectivity_is_backed_by_the_ior() {
    let mesh = mapped_mesh();
    let mut target = resolve(&mesh, ".material.reflectivity").unwrap();
    target.set_value(&[1.0], 0);
    let ior = mesh.borrow().material().unwrap().ior;
    assert!((ior - 7.0 / 3.0).abs() < 1e-12);
}

#[test]
fn a_whole_rotation_track_keeps_the_order_and_turns_the_quaternion() {
    let mesh = mapped_mesh();
    let mut target = resolve(&mesh, ".rotation").unwrap();
    target.set_value(&[9.0, 0.1, 0.2, 0.3], 1);
    let node = mesh.borrow();
    assert_eq!(node.rotation.to_array(), [0.1, 0.2, 0.3]);
    let mut expected = Quaternion::default();
    expected.set_from_euler(&node.rotation);
    assert_eq!(node.quaternion.to_array(), expected.to_array());
    assert!(node.matrix_world_needs_update);
}

#[test]
fn registered_properties_and_constants() {
    let node = Object3D::new_node();
    let fov = Rc::new(RefCell::new(vec![50.0]));
    let mut resolver = SceneResolver::new(node.clone());
    resolver.add_property(&node, "fov", fov.clone());
    let mut mixer = AnimationMixer::new(Box::new(resolver));
    let track = KeyframeTrack::number(".fov", vec![0.0, 1.0], vec![20.0, 40.0], None).unwrap();
    let action = mixer.clip_action(&AnimationClip::from_tracks("zoom", vec![track]), None, None);
    mixer.play(action);
    mixer.update(0.5);
    assert_eq!(*fov.borrow(), [30.0]);

    let mesh = mapped_mesh();
    let mut target = resolve(&mesh, ".material.side").unwrap();
    target.set_value(&[2.0], 0);
    target.set_value(&[99.0], 0);
    assert_eq!(mesh.borrow().material().unwrap().side, Side::Double);
}

/// `StringKeyframeTrack` on `.name`, the property three.js' own test uses.
#[test]
fn a_string_track_drives_a_string_property() {
    let node = Object3D::new_node();
    node.borrow_mut().name = "rest".into();
    let clip = |track| AnimationClip::from_tracks("names", vec![track]);
    let names = vec!["foo".to_string(), "bar".to_string()];
    let strings = KeyframeTrack::string(".name", vec![0.0, 1.0], names).unwrap();
    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(node.clone())));
    let action = mixer.clip_action(&clip(strings), None, None);
    mixer.play(action);
    mixer.update(0.5);
    assert_eq!(node.borrow().name, "foo");
    mixer.update(0.5);
    mixer.stop(action);
    assert_eq!(node.borrow().name, "rest");

    // A number is not a name.
    let numbers = KeyframeTrack::number(".name", vec![0.0, 1.0], vec![0.0, 1.0], None).unwrap();
    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(node.clone())));
    let action = mixer.clip_action(&clip(numbers), None, None);
    mixer.play(action);
    mixer.update(0.5);
    assert_eq!(node.borrow().name, "rest");
}

/// A track narrower than its property is left unbound rather than read past
/// its samples.
#[test]
fn a_track_too_narrow_for_its_property_is_skipped() {
    let node = Object3D::new_node();
    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(node.clone())));
    let track = KeyframeTrack::number(".position", vec![0.0, 1.0], vec![5.0, 6.0], None).unwrap();
    let action = mixer.clip_action(&AnimationClip::from_tracks("bad", vec![track]), None, None);
    mixer.play(action);
    mixer.update(0.5);
    assert_eq!(node.borrow().position.to_array(), [0.0; 3]);

    // Nor does it use the binding another clip already made.
    let values = vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0];
    let whole = KeyframeTrack::vector(".position", vec![0.0, 1.0], values, None).unwrap();
    let whole = mixer.clip_action(&AnimationClip::from_tracks("good", vec![whole]), None, None);
    mixer.play(whole);
    let narrow = KeyframeTrack::number(".position", vec![0.0, 1.0], vec![5.0, 6.0], None).unwrap();
    let narrow = mixer.clip_action(
        &AnimationClip::from_tracks("late", vec![narrow]),
        None,
        None,
    );
    mixer.play(narrow);
    mixer.update(0.25);
    assert_eq!(node.borrow().position.to_array(), [1.0, 2.0, 3.0]);
}

#[test]
fn clone_rebinds_skins_and_owns_its_state() {
    let root = Object3D::new_node();
    let mesh = skinned(&["hip", "spine"], 1.0);
    root.add(&mesh);
    let light = DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 1.0);
    let aim = light.borrow().light().unwrap().target.clone().unwrap();
    light.add(&aim);
    root.add(&light);
    let morphed = Mesh::new(morph_geometry(&["a"]), MeshBasicNodeMaterial::new());
    root.add(&morphed);

    let cloned = skeleton_utils::clone(&root);
    let children = cloned.children();
    assert_eq!(children.len(), 3);

    let (old, new) = (skeleton_of(&mesh), skeleton_of(&children[0]));
    assert!(!Rc::ptr_eq(&old, &new));
    assert!(ObjectRef::ptr_eq(
        &new.borrow().bones[0],
        &children[0].children()[0]
    ));
    assert!(!ObjectRef::ptr_eq(
        &new.borrow().bones[1],
        &old.borrow().bones[1]
    ));
    let inverse = |skeleton: &Rc<RefCell<Skeleton>>| skeleton.borrow().bone_inverses[1].elements;
    assert_eq!(inverse(&old), inverse(&new));

    let target = children[1].borrow().light().unwrap().target.clone();
    assert!(ObjectRef::ptr_eq(
        &target.unwrap(),
        &children[1].children()[0]
    ));

    let mut binding = resolve(&children[2], ".morphTargetInfluences[a]").unwrap();
    binding.set_value(&[1.0], 0);
    assert_eq!(influences(&children[2]), [1.0]);
    assert_eq!(influences(&morphed), [0.0]);
}

#[test]
fn retargeting_needs_a_skeleton() {
    let (source, target, _holder) = rigs();
    let plain = Object3D::new_node();
    for result in [
        skeleton_utils::retarget(&plain, &source, &options()),
        skeleton_utils::retarget(&target, &plain, &options()),
        skeleton_utils::retarget_clip(&plain, &source, &source_clip(), &options()).map(|_| ()),
    ] {
        assert!(matches!(result, Err(Error::MissingSkeleton { .. })));
    }
}

/// The retargeted clip plays on the target through its own `.bones[ name ]`.
#[test]
fn a_retargeted_clip_drives_the_target() {
    let (source, target, _holder) = rigs();
    let clip = skeleton_utils::retarget_clip(&target, &source, &source_clip(), &options()).unwrap();
    let skeleton = skeleton_of(&target);
    skeleton.borrow_mut().pose();
    let skull = skeleton.borrow().bones[2].clone();
    let rest = skull.borrow().quaternion.to_array();

    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(target.clone())));
    let action = mixer.clip_action(&clip, None, None);
    mixer.play(action);
    mixer.update(0.5);
    assert_ne!(skull.borrow().quaternion.to_array(), rest);
}

#[test]
fn morph_meshes_at_the_edges() {
    let mut mesh = MorphAnimMesh::new(morph_geometry(&["a_1"]), None);
    assert!(matches!(
        mesh.play_animation("run", 1.0),
        Err(Error::UnknownAnimation { .. })
    ));
    let clip = AnimationClip::create_from_morph_target_sequence("a", &["a_1"], 1.0, false);
    mesh.animations = vec![clip.unwrap()];
    let copy = mesh.clone();
    assert_eq!(copy.animations.len(), 1);
    assert!(copy.active_action.is_none());
    assert_eq!(copy.node().borrow().object_type, "MorphAnimMesh");
    assert!(!ObjectRef::ptr_eq(copy.node(), mesh.node()));

    // One frame lasts no time; three.js writes NaN here.
    let mut single = MorphBlendMesh::new(morph_geometry(&["a_1"]), None);
    single.play_animation("__default");
    single.update(0.1);
    assert_eq!(influences(single.node()), [1.0]);

    // No morph targets, and no such animation.
    let mut empty = MorphBlendMesh::new(Rc::new(box_geometry_default()), None);
    empty.play_animation("__default");
    empty.update(0.1);
    assert_eq!(empty.get_animation_duration("__default"), -1.0);
    assert_eq!(empty.get_animation_time("__default"), 0.0);
}

#[test]
fn material_tracks_address_grouped_lines_and_points() {
    use three_rs::objects::{Line, LineSegments, Points};

    for create in [
        Line::with_materials,
        LineSegments::with_materials,
        Points::with_materials,
    ] {
        let object = create(
            Rc::new(BufferGeometry::new()),
            vec![MeshBasicNodeMaterial::new(); 2],
        );
        let mut second = resolve(&object, ".material[1].opacity").unwrap();
        second.set_value(&[0.25], 0);
        assert_eq!(read(&*second), [0.25]);
        assert_eq!(
            read(&*resolve(&object, ".material[0].opacity").unwrap()),
            [1.0]
        );
        assert!(resolve(&object, ".material[2].opacity").is_none());
    }
}
