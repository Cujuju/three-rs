//! Compiled sample and three.js oracle for `docs/scene-graph.md#positional-audio-poses`.
//!
//! Verifies that the pose extraction helpers shown in `docs/scene-graph.md`
//! match the world-space position, forward, and up vectors computed by
//! three.js' `AudioListener` and `PositionalAudio` (`tools/audio_poses_reference.mjs`).

use std::path::Path;
use std::process::Command;

use serde_json::Value;
use three_rs::{
    Group, Matrix4, Object3D, OrthographicCamera, PerspectiveCamera, Quaternion, RenderCamera,
    Scene, Vector3,
};

const TOLERANCE: f64 = 1e-12;

fn listener_pose(matrix_world: &Matrix4) -> (Vector3, Vector3, Vector3) {
    let mut position = Vector3::ZERO;
    let mut quaternion = Quaternion::default();
    let mut scale = Vector3::ZERO;
    matrix_world.decompose(&mut position, &mut quaternion, &mut scale);

    let mut forward = Vector3::new(0.0, 0.0, -1.0);
    forward.apply_quaternion(&quaternion);

    let mut up = Vector3::new(0.0, 1.0, 0.0);
    up.apply_quaternion(&quaternion);

    (position, forward, up)
}

fn source_pose(matrix_world: &Matrix4) -> (Vector3, Vector3) {
    let mut position = Vector3::ZERO;
    let mut quaternion = Quaternion::default();
    let mut scale = Vector3::ZERO;
    matrix_world.decompose(&mut position, &mut quaternion, &mut scale);

    let mut forward = Vector3::new(0.0, 0.0, 1.0);
    forward.apply_quaternion(&quaternion);

    (position, forward)
}

#[track_caller]
fn assert_vec3_close(actual: Vector3, expected: [f64; 3], label: &str) {
    let actual_arr = [actual.x, actual.y, actual.z];
    for (i, (a, e)) in actual_arr.iter().zip(expected).enumerate() {
        assert!(
            (a - e).abs() <= TOLERANCE,
            "{label}[{i}]: port {a:e}, three {e:e} (port {actual_arr:?}, three {expected:?})"
        );
    }
}

fn json_vec3(value: &Value) -> [f64; 3] {
    let arr = value.as_array().expect("a 3-element JSON array");
    assert_eq!(arr.len(), 3);
    [
        arr[0].as_f64().unwrap(),
        arr[1].as_f64().unwrap(),
        arr[2].as_f64().unwrap(),
    ]
}

/// The rig and speaker-mount scales, as in `SCALES` of the reference script.
const UNIFORM: [[f64; 3]; 2] = [[2.0, 2.0, 2.0], [1.5, 1.5, 1.5]];
const NON_UNIFORM: [[f64; 3]; 2] = [[3.0, 1.0, 1.0], [1.0, 2.0, 0.5]];
const NEGATIVE: [[f64; 3]; 2] = [[-1.0, 1.0, 1.0], [1.0, 1.0, -2.0]];

fn build_parented_scene(
    [rig_scale, mount_scale]: [[f64; 3]; 2],
) -> (
    Scene,
    PerspectiveCamera,
    three_rs::ObjectRef,
    three_rs::ObjectRef,
) {
    let scene = Scene::new();

    let rig = Group::new();
    {
        let mut r = rig.borrow_mut();
        r.position.set(1.5, -0.5, 2.0);
        r.set_rotation(0.2, 0.7, -0.15);
        r.scale.set(rig_scale[0], rig_scale[1], rig_scale[2]);
    }

    let camera = PerspectiveCamera::new(60.0, 16.0 / 9.0, 0.1, 100.0);
    {
        let mut c = camera.node.borrow_mut();
        c.position.set(0.0, 1.7, 0.25);
        c.set_rotation(-0.35, 0.45, 0.1);
    }
    rig.add(&camera.node);

    let listener = Object3D::new_node();
    {
        let mut l = listener.borrow_mut();
        l.position.set(0.1, -0.05, -0.2);
        l.set_rotation(0.05, -0.25, 0.12);
    }
    camera.node.add(&listener);
    scene.add(&rig);

    let speaker_mount = Group::new();
    {
        let mut m = speaker_mount.borrow_mut();
        m.position.set(-3.0, 1.25, -4.5);
        m.set_rotation(-0.4, 1.1, 0.25);
        m.scale.set(mount_scale[0], mount_scale[1], mount_scale[2]);
    }

    let source = Object3D::new_node();
    {
        let mut s = source.borrow_mut();
        s.position.set(0.5, -0.75, 1.2);
        s.set_rotation(0.3, -0.6, 0.5);
    }
    speaker_mount.add(&source);
    scene.add(&speaker_mount);

    (scene, camera, listener, source)
}

#[test]
fn listener_and_source_pose_invariants() {
    let (scene, camera, _, source) = build_parented_scene(UNIFORM);
    scene.update_matrix_world();

    let (cam_pos, cam_fwd, cam_up) = listener_pose(&camera.matrix_world());
    assert!((cam_fwd.length() - 1.0).abs() <= TOLERANCE);
    assert!((cam_up.length() - 1.0).abs() <= TOLERANCE);
    assert!(cam_fwd.dot(&cam_up).abs() <= TOLERANCE);

    // `ObjectRef::get_world_direction()` returns local +Z, opposite to the
    // camera/listener forward (-Z).
    let cam_plus_z = camera.node.get_world_direction();
    assert_vec3_close(
        cam_fwd,
        [-cam_plus_z.x, -cam_plus_z.y, -cam_plus_z.z],
        "camera forward is -get_world_direction",
    );

    let (src_pos, src_fwd) = source_pose(&source.borrow().matrix_world);
    assert!((src_fwd.length() - 1.0).abs() <= TOLERANCE);

    // Single-node ancestor refresh produces the same pose as a full scene walk.
    let (_fresh_scene, _, _, fresh_source) = build_parented_scene(UNIFORM);
    fresh_source.update_world_matrix(true, false);
    let (fresh_pos, fresh_fwd) = source_pose(&fresh_source.borrow().matrix_world);
    assert_vec3_close(fresh_pos, [src_pos.x, src_pos.y, src_pos.z], "source pos");
    assert_vec3_close(fresh_fwd, [src_fwd.x, src_fwd.y, src_fwd.z], "source fwd");

    // Standalone PerspectiveCamera (not added to a Scene) updates itself and
    // its child listener via `camera.update_matrix_world()`.
    let mut standalone = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
    standalone.node.borrow_mut().position.set(1.0, 2.0, 3.0);
    standalone
        .node
        .borrow_mut()
        .set_rotation(0.0, std::f64::consts::FRAC_PI_2, 0.0);
    let child_listener = Object3D::new_node();
    child_listener.borrow_mut().position.set(0.0, 0.0, -1.0);
    standalone.node.add(&child_listener);
    standalone.update_matrix_world();
    let (pos, fwd, up) = listener_pose(&child_listener.borrow().matrix_world);
    assert_vec3_close(pos, [0.0, 2.0, 3.0], "standalone child listener pos");
    assert_vec3_close(fwd, [-1.0, 0.0, 0.0], "standalone child listener fwd");
    assert_vec3_close(up, [0.0, 1.0, 0.0], "standalone child listener up");

    // OrthographicCamera exposes the same `RenderCamera::matrix_world()`.
    let mut ortho = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    {
        let mut o = ortho.node.borrow_mut();
        o.position.set(4.0, 5.0, 6.0);
        o.set_rotation(0.0, std::f64::consts::FRAC_PI_2, 0.0);
    }
    ortho.update_matrix_world();
    let (ortho_pos, ortho_fwd, ortho_up) = listener_pose(&ortho.matrix_world());
    assert_vec3_close(ortho_pos, [4.0, 5.0, 6.0], "ortho pos");
    assert_vec3_close(ortho_fwd, [-1.0, 0.0, 0.0], "ortho fwd");
    assert_vec3_close(ortho_up, [0.0, 1.0, 0.0], "ortho up");

    // Same matrix yields opposite Z direction for listener vs source.
    let (same_pos, same_src_fwd) = source_pose(&camera.matrix_world());
    assert_vec3_close(same_pos, [cam_pos.x, cam_pos.y, cam_pos.z], "same pos");
    assert_vec3_close(
        same_src_fwd,
        [-cam_fwd.x, -cam_fwd.y, -cam_fwd.z],
        "source forward opposes listener forward",
    );
}

#[test]
fn parented_listener_and_source_match_three_js() {
    let three = three_rs::testing::three_js_dir();
    if !three.join("src/audio/AudioListener.js").is_file() {
        assert!(
            std::env::var_os("CI").is_none(),
            "missing three.js at {}",
            three.display()
        );
        eprintln!("skipped audio poses oracle: set THREE_JS_DIR");
        return;
    }

    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/audio_poses_reference.mjs");
    let output = match Command::new("node").arg(script).arg(three).output() {
        Ok(output) => output,
        Err(err)
            if err.kind() == std::io::ErrorKind::NotFound && std::env::var_os("CI").is_none() =>
        {
            eprintln!("skipped audio poses oracle: install Node");
            return;
        }
        Err(err) => panic!("cannot run three.js audio oracle: {err}"),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let reference: Value = serde_json::from_slice(&output.stdout).expect("JSON from oracle");
    assert_eq!(reference["revision"], "187dev");

    let cases = reference["cases"].as_array().expect("one case per scale");
    assert_eq!(cases.len(), 3);
    for (scales, case) in [UNIFORM, NON_UNIFORM, NEGATIVE].into_iter().zip(cases) {
        let (scene, camera, listener, source) = build_parented_scene(scales);
        scene.update_matrix_world();

        let (cam_pos, cam_fwd, cam_up) = listener_pose(&camera.matrix_world());
        assert_vec3_close(
            cam_pos,
            json_vec3(&case["camera_listener"]["position"]),
            "camera listener position",
        );
        assert_vec3_close(
            cam_fwd,
            json_vec3(&case["camera_listener"]["forward"]),
            "camera listener forward",
        );
        assert_vec3_close(
            cam_up,
            json_vec3(&case["camera_listener"]["up"]),
            "camera listener up",
        );

        let (child_pos, child_fwd, child_up) = listener_pose(&listener.borrow().matrix_world);
        assert_vec3_close(
            child_pos,
            json_vec3(&case["child_listener"]["position"]),
            "child listener position",
        );
        assert_vec3_close(
            child_fwd,
            json_vec3(&case["child_listener"]["forward"]),
            "child listener forward",
        );
        assert_vec3_close(
            child_up,
            json_vec3(&case["child_listener"]["up"]),
            "child listener up",
        );

        let (src_pos, src_fwd) = source_pose(&source.borrow().matrix_world);
        assert_vec3_close(
            src_pos,
            json_vec3(&case["source"]["position"]),
            "source position",
        );
        assert_vec3_close(
            src_fwd,
            json_vec3(&case["source"]["orientation"]),
            "source orientation",
        );
    }
}
