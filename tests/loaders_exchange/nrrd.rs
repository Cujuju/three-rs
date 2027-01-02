use serde_json::{json, Value};
use three_rs::addons::misc::{Volume, VolumeAxis, VolumeData};
use three_rs::loaders::NrrdLoader;

use crate::check;
use crate::describe::{array, number, numbers};

fn volume_data(data: &VolumeData) -> (&'static str, Value) {
    match data {
        VolumeData::U8(v) => ("Uint8Array", array(v)),
        VolumeData::I8(v) => ("Int8Array", array(v)),
        VolumeData::U16(v) => ("Uint16Array", array(v)),
        VolumeData::I16(v) => ("Int16Array", array(v)),
        VolumeData::U32(v) => ("Uint32Array", array(v)),
        VolumeData::I32(v) => ("Int32Array", array(v)),
        VolumeData::F32(v) => ("Float32Array", array(v)),
        VolumeData::F64(v) => ("Float64Array", array(v)),
    }
}

/// The corners and centre of the plane at `at`; null where three throws.
fn plane(volume: &Volume, axis: VolumeAxis, at: f64) -> Value {
    let Ok(plane) = volume.extract_perpendicular_plane(axis, at) else {
        return Value::Null;
    };
    let (w, h) = (plane.i_length, plane.j_length);
    let access = [(0, 0), (w - 1, 0), (0, h - 1), (w / 2, h / 2)];
    json!({
        "lengths": [w, h],
        "size": numbers(&[plane.plane_width, plane.plane_height]),
        "matrix": numbers(&plane.matrix.elements),
        "access": access.map(|(i, j)| plane.slice_access(i, j)),
    })
}

#[test]
fn nrrd_matches_three() {
    check("nrrd", |bytes, options, _| {
        let mut loader = NrrdLoader::new();
        loader.set_segmentation(options["segmentation"] == true);
        let nrrd = loader.parse(bytes)?;
        let (v, header) = (&nrrd.volume, &nrrd.header);
        let (data_type, data) = volume_data(&v.data);

        let mut planes = json!({});
        let axes = [
            (VolumeAxis::X, "x"),
            (VolumeAxis::Y, "y"),
            (VolumeAxis::Z, "z"),
        ];
        for (i, (axis, name)) in axes.into_iter().enumerate() {
            for at in [0.0, (v.ras_dimensions[i] / 2.0).floor()] {
                planes[format!("{name} {at}")] = plane(v, axis, at);
            }
        }
        let axis_order = v
            .axis_order
            .map(|axis| axes.iter().find(|a| a.0 == axis).unwrap().1);
        Ok(json!({
            "type": data_type,
            "data": data,
            "dimensions": [v.x_length, v.y_length, v.z_length],
            "axisOrder": axis_order.concat(),
            "spacing": numbers(&v.spacing),
            "matrix": numbers(&v.matrix.elements),
            "inverseMatrix": numbers(&v.inverse_matrix.elements),
            "RASDimensions": numbers(&v.ras_dimensions),
            "window": numbers(&[v.window_low, v.window_high, v.lower_threshold, v.upper_threshold]),
            "segmentation": v.segmentation,
            "header": {
                "type": header.data_type,
                "sizes": numbers(&header.sizes),
                "vectors": header.vectors.iter().map(|v| numbers(v)).collect::<Vec<_>>(),
                "space": header.space,
                "origin": header.space_origin,
                "dim": number(header.dim.unwrap_or(f64::NAN)),
            },
            "planes": planes,
            "reverseAccess": v.reverse_access(17),
        }))
    });
}
