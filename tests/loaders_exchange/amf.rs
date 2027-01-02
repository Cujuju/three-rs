use serde_json::json;
use three_rs::loaders::AmfLoader;

use crate::check;
use crate::describe::{materials, numbers, object};

#[test]
fn amf_matches_three() {
    check("amf", |bytes, _, _| {
        let scene = AmfLoader::new().parse(bytes)?;
        let mut phong = Vec::new();
        scene.traverse(&mut |node| {
            phong.extend(materials(&node.borrow()).map(|m| {
                json!({
                    "color": numbers(&[m.color.r, m.color.g, m.color.b]),
                    "opacity": m.opacity,
                    "transparent": m.transparent,
                    "flatShading": m.flat_shading,
                })
            }));
        });
        let user_data = scene.borrow().user_data.clone();
        Ok(json!({ "scene": object(&scene), "materials": phong, "userData": user_data }))
    });
}
