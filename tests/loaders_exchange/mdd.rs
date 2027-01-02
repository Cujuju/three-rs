use serde_json::json;
use three_rs::loaders::MddLoader;

use crate::check;
use crate::describe::{attribute, clip};

#[test]
fn mdd_matches_three() {
    check("mdd", |bytes, _, _| {
        let mdd = MddLoader::new().parse(bytes)?;
        let targets = mdd.morph_target_names.iter().zip(&mdd.morph_targets);
        Ok(json!({
            "clip": clip(&mdd.clip),
            "morphTargets": targets
                .map(|(name, a)| json!({ "name": name, "attribute": attribute(a) }))
                .collect::<Vec<_>>(),
        }))
    });
}
