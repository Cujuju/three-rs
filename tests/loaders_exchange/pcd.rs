use serde_json::json;
use three_rs::loaders::PcdLoader;
use three_rs::objects::Payload;

use crate::check;
use crate::describe::geometry;

#[test]
fn pcd_matches_three() {
    check("pcd", |bytes, options, _| {
        let mut loader = PcdLoader::new();
        if let Some(little_endian) = options["littleEndian"].as_bool() {
            loader.little_endian = little_endian;
        }
        let object = loader.parse(bytes)?;
        let object = object.borrow();
        let Payload::Points(points) = &object.payload else {
            panic!("not a Points");
        };
        let material = points.material.as_ref().unwrap();
        Ok(json!({
            "geometry": geometry(&points.geometry),
            "material": {
                "size": material.size,
                "vertexColors": material.vertex_colors,
                "transparent": material.transparent,
                "sizeAttenuation": material.size_attenuation,
            },
        }))
    });
}

/// A size no field needs is no reason to walk the points: this declares more
/// than memory holds, in a few bytes.
#[test]
fn pcd_point_counts_are_bounded_by_the_data() {
    let header = |fields: &str, size: u32| {
        format!("\nFIELDS {fields}\nSIZE {size}\nTYPE F\nPOINTS 1000000000000\nDATA binary\n")
    };
    let loader = PcdLoader::new();
    assert!(loader.parse(header("x", 0).as_bytes()).is_err());
    assert!(loader.parse(header("other", 4).as_bytes()).is_ok());

    // Two compressed bytes that claim to be 4 GiB.
    let mut compressed = b"\nFIELDS x\nSIZE 4\nTYPE F\nPOINTS 1\nDATA binary_compressed\n".to_vec();
    compressed.extend([2, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0]);
    assert!(loader.parse(&compressed).is_err());
}
