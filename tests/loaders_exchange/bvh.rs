use serde_json::json;
use three_rs::animation::{AnimationMixer, SceneResolver};
use three_rs::loaders::BvhLoader;

use crate::describe::{array, clip, numbers, object};
use crate::{check, text};

#[test]
fn bvh_matches_three() {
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
