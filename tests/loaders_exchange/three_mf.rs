use serde_json::json;
use three_rs::loaders::{ThreeMfExtension, ThreeMfLoader, ThreeMfMesh, XmlElement};

use crate::check;
use crate::describe::object;
use crate::materials::Requests;

/// The extension of `cases/three_mf.mjs`: raises every vertex by what the
/// model says in an attribute of its namespace.
struct Lift;

impl ThreeMfExtension for Lift {
    fn namespace(&self) -> &str {
        "urn:lift"
    }

    fn apply(&self, model: &XmlElement, prefix: &str, mesh: &mut ThreeMfMesh) {
        let by = model.attribute(&format!("{prefix}:by")).unwrap();
        let by: f32 = by.parse().unwrap();
        for z in mesh.vertices.iter_mut().skip(2).step_by(3) {
            *z += by;
        }
    }
}

#[test]
fn three_mf_matches_three() {
    check("three_mf", |bytes, _, _| {
        let mut loader = ThreeMfLoader::new();
        loader.add_extension(Lift);
        let scene = loader.parse(bytes)?;
        Ok(
            json!({ "scene": object(&scene), "materials": Requests::default().all_materials(&scene) }),
        )
    });
}
