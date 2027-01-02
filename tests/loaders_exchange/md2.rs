use serde_json::json;
use three_rs::loaders::Md2Loader;

use crate::check;
use crate::describe::{clip, geometry};

#[test]
fn md2_matches_three() {
    check("md2", |bytes, _, _| {
        let md2 = Md2Loader::new().parse(bytes)?;
        Ok(json!({
            "geometry": geometry(&md2.geometry),
            "animations": md2.animations.iter().map(clip).collect::<Vec<_>>(),
            "morphTargetNames": md2.morph_target_names,
        }))
    });
}
