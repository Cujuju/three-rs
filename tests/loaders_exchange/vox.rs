use serde_json::json;
use three_rs::loaders::{build_data_3d_texture, build_mesh, VoxChunk, VoxLoader};

use crate::check;
use crate::describe::{array, object};

#[test]
fn vox_matches_three() {
    check("vox", |bytes, _, _| {
        let vox = VoxLoader::new().parse(bytes)?;
        let mut chunks = Vec::new();
        for chunk in &vox.chunks {
            let texture = build_data_3d_texture(chunk)?;
            let texture = texture.borrow();
            chunks.push(json!({
                "size": chunk.size,
                "data": array(&chunk.data),
                "palette": array(&chunk.palette),
                "mesh": object(&build_mesh(chunk)?),
                "texture": {
                    "size": [texture.width, texture.height, texture.depth],
                    "data": array(texture.data.as_ref().unwrap()),
                },
            }));
        }
        Ok(json!({ "chunks": chunks, "scene": vox.scene.as_ref().map(object) }))
    });
}

#[test]
fn a_model_larger_than_its_voxels_can_fill_is_refused() {
    let chunk = |side| VoxChunk {
        palette: Default::default(),
        size: [1, side, 1],
        data: vec![0, 255, 0, 1],
    };
    assert!(build_mesh(&chunk(256)).is_ok());
    assert!(build_mesh(&chunk(257)).is_err());
    assert!(build_data_3d_texture(&chunk(257)).is_err());
}
