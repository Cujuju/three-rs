//! three.js 5f610f5 uses `NodeMaterial.setupPosition()` for shadow materials.
//! Checked both receiver probes with its `Raycaster` against each posed box.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::core::BufferAttribute;
use three_rs::objects::{Bone, Skeleton, SkinnedMesh};
use three_rs::{BufferGeometry, Mesh, ObjectRef};

use super::{
    assert_lit, assert_shadowed, caster_geometry, gpu, Light, ShadowMapType, Stage, SHADOW_X,
};

#[track_caller]
fn check_shadow(stage: &mut Stage, expected_x: f64) {
    let [shadow, clear] = stage.render_at([expected_x, -expected_x]);
    assert_shadowed(shadow, &format!("{:?} at x={expected_x}", stage.light));
    assert_lit(clear, &format!("{:?} at x={}", stage.light, -expected_x));
}

fn absolute_morph(light: Light) {
    let mut stage = Stage::new(light, ShadowMapType::Pcf);
    let x = light.caster_x(SHADOW_X);
    // Offset the vertices themselves so a missing base weight adds the two centres.
    let mut base = caster_geometry();
    base.translate(-x, 0.0, 0.0);
    let mut target = caster_geometry();
    target.translate(x, 0.0, 0.0);
    base.set_morph_attribute("position", vec![target.position().unwrap().clone()]);
    let caster = Mesh::new(Rc::new(base), None);
    stage.place_caster(&caster, 0.0);
    for (weight, expected_x) in [(1.0, SHADOW_X), (0.0, -SHADOW_X)] {
        caster
            .borrow_mut()
            .mesh_mut()
            .unwrap()
            .morph_target_influences[0] = weight;
        check_shadow(&mut stage, expected_x);
    }
}

#[test]
fn planar_shadow_follows_absolute_morph() {
    let _gpu = gpu();
    absolute_morph(Light::Directional);
    absolute_morph(Light::Spot);
}

#[test]
fn point_shadow_follows_absolute_morph() {
    let _gpu = gpu();
    absolute_morph(Light::Point);
}

fn bind_box(stage: &Stage, mut geometry: BufferGeometry) -> (ObjectRef, ObjectRef) {
    let count = geometry.position().unwrap().count();
    geometry.set_attribute(
        "skinIndex",
        BufferAttribute::uint16(vec![0; count * 4], 4, false),
    );
    geometry.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(count), 4),
    );
    let caster = SkinnedMesh::new(Rc::new(geometry), None);
    stage.place_caster(&caster, stage.light.caster_x(-SHADOW_X));
    let bone = Bone::new();
    caster.add(&bone);
    let skeleton = Skeleton::new(vec![bone.clone()], None);
    SkinnedMesh::bind(&caster, Rc::new(RefCell::new(skeleton)), None);
    (caster, bone)
}

#[test]
fn shadow_follows_the_current_bone_pose() {
    let _gpu = gpu();
    for light in Light::ALL {
        let mut stage = Stage::new(light, ShadowMapType::Pcf);
        let (_, bone) = bind_box(&stage, caster_geometry());
        bone.borrow_mut().position.x = 2.0 * light.caster_x(SHADOW_X);
        check_shadow(&mut stage, SHADOW_X);
        bone.borrow_mut().position.x = 0.0;
        check_shadow(&mut stage, -SHADOW_X);
    }
}

#[test]
fn shadow_applies_relative_morph_before_skinning() {
    let _gpu = gpu();
    for light in Light::ALL {
        let mut stage = Stage::new(light, ShadowMapType::Pcf);
        let x = light.caster_x(SHADOW_X);
        let mut geometry = caster_geometry();
        let count = geometry.position().unwrap().count();
        let delta = BufferAttribute::new([x as f32, 0.0, 0.0].repeat(count), 3);
        geometry.set_morph_attribute("position", vec![delta]);
        geometry.morph_targets_relative = true;
        let (caster, bone) = bind_box(&stage, geometry);
        // The bone doubles the morph offset from the bind point: -x + 2*x = x.
        bone.borrow_mut().scale.x = 2.0;
        let weights = caster
            .borrow()
            .skinned_mesh()
            .unwrap()
            .morph_target_influences
            .clone();
        // Compile at zero weight. Both passes must reuse the program after a pose change.
        stage.renderer.compile(&stage.scene, &mut stage.camera);
        for (weight, expected_x) in [(1.0, SHADOW_X), (0.0, -SHADOW_X)] {
            weights.borrow_mut()[0] = weight;
            check_shadow(&mut stage, expected_x);
            assert_eq!(stage.renderer.info().build.programs_compiled, 0);
        }
    }
}
