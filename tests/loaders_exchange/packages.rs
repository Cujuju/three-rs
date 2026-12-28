//! The formats that may be archives: `cases/amf.mjs` and `cases/3mf.mjs`.

use serde_json::{json, Value};
use three_rs::core::ObjectRef;
use three_rs::loaders::{AmfLoader, ThreeMfExtension, ThreeMfLoader, ThreeMfMesh, XmlElement};

use crate::check;
use crate::describe::{materials, object};
use crate::materials::Requests;

/// The materials of every mesh.
fn all_materials(scene: &ObjectRef, requests: &Requests) -> Vec<Value> {
    let mut out = Vec::new();
    scene.traverse(&mut |node| {
        out.extend(materials(&node.borrow()).map(|m| requests.material(m)));
    });
    out
}

#[test]
fn amf() {
    check("amf", |bytes, _, _| {
        let scene = AmfLoader::new().parse(bytes)?;
        let user_data = scene.borrow().user_data.clone();
        Ok(json!({
            "scene": object(&scene),
            "materials": all_materials(&scene, &Requests::default()),
            "userData": user_data,
        }))
    });
}

/// The extension of `cases/3mf.mjs`: raises every vertex by what the model
/// says in an attribute of its namespace.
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
fn three_mf() {
    check("3mf", |bytes, _, _| {
        let requests = Requests::default();
        let recorder = requests.clone();
        let mut loader = ThreeMfLoader::new();
        loader.add_extension(Lift);
        loader.set_texture_loader(move |bytes, mime| Ok(recorder.embedded(bytes, mime)));
        let scene = loader.parse(bytes)?;
        Ok(json!({
            "scene": object(&scene),
            "materials": all_materials(&scene, &requests),
        }))
    });
}

#[test]
fn zip_inflation_stops_at_the_directory_size() {
    const CENTRAL_HEADER: &[u8] = b"PK\x01\x02";
    const SIZE_OFFSET: usize = 24;
    let cases: Value = serde_json::from_str(include_str!("../exchange/amf.json")).unwrap();
    let mut bytes = crate::hex(cases["zip"]["hex"].as_str().unwrap());
    let directory = bytes
        .windows(CENTRAL_HEADER.len())
        .position(|w| w == CENTRAL_HEADER)
        .unwrap();
    let size = directory + SIZE_OFFSET;
    bytes[size..size + 4].copy_from_slice(&0u32.to_le_bytes());
    let error = AmfLoader
        .parse(&bytes)
        .expect_err("entry inflates past zero");
    assert!(
        error
            .to_string()
            .contains("decompresses to more than expected"),
        "{error}"
    );
}
