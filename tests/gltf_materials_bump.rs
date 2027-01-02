//! Tests for `EXT_materials_bump` in `GltfLoader`.

use std::path::PathBuf;

use serde_json::json;
use three_rs::loaders::GltfLoader;
use three_rs::materials::MaterialKind;
use three_rs::math::ColorSpace;

// 1x1 white PNG, base64-encoded.
const WHITE_PNG_DATA_URI: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=";

#[test]
fn ext_materials_bump_populates_bump_map_scale_and_physical_kind() {
    let doc = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["EXT_materials_bump"],
        "extensionsRequired": ["EXT_materials_bump"],
        "buffers": [{
            "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA",
            "byteLength": 36
        }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
        "accessors": [{
            "bufferView": 0,
            "componentType": 5126,
            "count": 3,
            "type": "VEC3"
        }],
        "images": [{ "uri": WHITE_PNG_DATA_URI }],
        "textures": [{ "source": 0 }],
        "materials": [
            {
                "name": "Bumpy",
                "extensions": {
                    "EXT_materials_bump": {
                        "bumpFactor": 2.5,
                        "bumpTexture": { "index": 0 }
                    }
                }
            },
            {
                "name": "DefaultBump",
                "extensions": {
                    "EXT_materials_bump": {}
                }
            }
        ],
        "meshes": [
            { "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] },
            { "primitives": [{ "attributes": { "POSITION": 0 }, "material": 1 }] }
        ],
        "scene": 0,
        "scenes": [{ "nodes": [0, 1] }],
        "nodes": [
            { "name": "BumpyNode", "mesh": 0 },
            { "name": "DefaultBumpNode", "mesh": 1 }
        ]
    });

    let gltf = GltfLoader::parse(doc.to_string().as_bytes(), PathBuf::from(".")).unwrap();

    assert_eq!(gltf.materials[0].bump_factor, Some(2.5));
    assert_eq!(
        gltf.materials[0].bump_texture.as_ref().map(|t| t.index),
        Some(0)
    );
    assert_eq!(gltf.materials[1].bump_factor, Some(1.0));
    assert!(gltf.materials[1].bump_texture.is_none());

    let children = gltf.scene.children();
    let mat0 = children[0]
        .borrow()
        .mesh()
        .unwrap()
        .material
        .clone()
        .unwrap();
    assert_eq!(mat0.kind, MaterialKind::Physical);
    assert!((mat0.bump_scale - 2.5).abs() < 1e-12);
    let bump_map = mat0.bump_map.as_ref().expect("bump_map assigned");
    assert_eq!(bump_map.color_space(), ColorSpace::NoColorSpace);

    let mat1 = children[1]
        .borrow()
        .mesh()
        .unwrap()
        .material
        .clone()
        .unwrap();
    assert_eq!(mat1.kind, MaterialKind::Physical);
    assert!((mat1.bump_scale - 1.0).abs() < 1e-12);
    assert!(mat1.bump_map.is_none());
}
