use super::{boolean, integer, invalid, list, number, reject, string};
use crate::core::BufferGeometry;
use crate::geometries::{box_geometry, plane_geometry, sphere_geometry_full};
use crate::loaders::BufferGeometryLoader;
use crate::Error;
use serde_json::Value;
use std::f64::consts::{PI, TAU};

// Bound procedural expansion independently of input file size. One million
// quads already need roughly 56 MiB of vertex and index storage.
const MAX_QUADS: u64 = 1 << 20;

pub(super) fn parse(d: &Value) -> Result<BufferGeometry, Error> {
    if boolean(d, "isInstancedBufferGeometry", false)? {
        return Err(invalid("isInstancedBufferGeometry"));
    }
    let kind = string(d, "type")?;
    if kind == "BufferGeometry" {
        return buffer(d);
    }
    let sphere = kind == "SphereGeometry";
    let x = integer(d, "widthSegments", if sphere { 32 } else { 1 })?;
    let y = integer(d, "heightSegments", if sphere { 16 } else { 1 })?;
    let z = integer(d, "depthSegments", 1)?;
    if x == 0 || y == 0 || z == 0 || [x, y, z].into_iter().any(|n| u64::from(n) > MAX_QUADS) {
        return Err(invalid("geometry segments"));
    }
    let (x, y, z) = (u64::from(x), u64::from(y), u64::from(z));
    let quads = match kind {
        "BoxGeometry" => 2 * (x * y + x * z + y * z),
        "PlaneGeometry" => x * y,
        "SphereGeometry" => x.max(3) * y.max(2),
        _ => return Err(invalid(format!("geometry type {kind}"))),
    };
    if quads > MAX_QUADS {
        return Err(invalid("geometry segments"));
    }
    let (x, y, z) = (x as usize, y as usize, z as usize);
    let width = number(d, "width", 1.)?;
    let height = number(d, "height", 1.)?;
    let mut g = match kind {
        "BoxGeometry" => box_geometry(width, height, number(d, "depth", 1.)?, x, y, z),
        "PlaneGeometry" => plane_geometry(width, height, x, y),
        _ => sphere_geometry_full(
            number(d, "radius", 1.)?,
            x,
            y,
            number(d, "phiStart", 0.)?,
            number(d, "phiLength", TAU)?,
            number(d, "thetaStart", 0.)?,
            number(d, "thetaLength", PI)?,
        ),
    };
    if let Some(v) = d.get("name") {
        g.name = v
            .as_str()
            .ok_or_else(|| invalid("geometry name"))?
            .to_owned();
    }
    if let Some(v) = d.get("userData") {
        g.user_data = v
            .as_object()
            .ok_or_else(|| invalid("geometry userData"))?
            .clone();
    }
    Ok(g)
}

fn buffer(d: &Value) -> Result<BufferGeometry, Error> {
    let data = &d["data"];
    reject(
        data,
        &["morphAttributes", "interleavedBuffers", "arrayBuffers"],
    )?;
    let attributes = data["attributes"]
        .as_object()
        .ok_or_else(|| invalid("attributes"))?;
    let positions = attributes
        .get("position")
        .ok_or_else(|| invalid("position"))?;
    let vertices = positions["array"]
        .as_array()
        .ok_or_else(|| invalid("position array"))?
        .len()
        / 3;
    for (key, attr) in attributes {
        reject(
            attr,
            &["isInterleavedBufferAttribute", "isInstancedBufferAttribute"],
        )?;
        let size = integer(attr, "itemSize", 0)? as usize;
        let values = attr["array"].as_array().ok_or_else(|| invalid(key))?;
        if !(1..=4).contains(&size)
            || (key == "position" && size != 3)
            || values.len() != vertices * size
        {
            return Err(invalid(format!("attribute {key}")));
        }
    }
    let count = if let Some(index) = data.get("index") {
        let indices = index["array"].as_array().ok_or_else(|| invalid("index"))?;
        for i in indices {
            let n = i.as_u64().ok_or_else(|| invalid("index"))?;
            if n >= vertices as u64 || (index["type"] == "Uint16Array" && n > u64::from(u16::MAX)) {
                return Err(invalid("index range"));
            }
        }
        indices.len()
    } else {
        vertices
    };
    for key in ["groups", "drawcalls", "offsets"] {
        for group in list(data, key)? {
            let start = integer(group, "start", 0)? as usize;
            let length = integer(group, "count", 0)? as usize;
            if !group.is_object() || start > count || length > count - start {
                return Err(invalid("geometry group range"));
            }
        }
    }
    BufferGeometryLoader::new().parse(d)
}
