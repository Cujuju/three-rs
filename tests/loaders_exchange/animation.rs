use serde_json::{json, Value};
use three_rs::loaders::AnimationLoader;

use crate::describe::clip;
use crate::{check, text};

#[test]
fn animation_matches_three() {
    check("animation", |bytes, _, _| {
        let json: Value = serde_json::from_str(text(bytes)).unwrap();
        let clips = AnimationLoader::new().parse(&json)?;
        let clips = clips.iter().map(|c| {
            let mut out = clip(c);
            out["uuid"] = json!(c.uuid);
            out["blendMode"] = json!(c.blend_mode.as_number());
            out["userData"] = json!(c.user_data);
            out
        });
        Ok(clips.collect())
    });
}

#[test]
fn a_file_of_clips_loads() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("clips.json");
    std::fs::write(&path, r#"[{ "name": "a", "duration": 2, "tracks": [] }]"#).unwrap();
    let clips = AnimationLoader::new().load(&path).unwrap();
    assert_eq!((clips.len(), clips[0].duration), (1, 2.0));

    std::fs::write(&path, "[").unwrap();
    assert!(AnimationLoader::new().load(&path).is_err());
}
