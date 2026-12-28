//! Port of `three.js/examples/jsm/geometries/ParametricGeometry.js`.

use crate::addons::geometry_access::push_vector3;
use crate::core::{BufferAttribute, BufferGeometry};
use crate::math::Vector3;

/// The parameter step of the finite differences behind the normals.
const EPS: f64 = 0.00001;

const DEFAULT_SEGMENTS: usize = 8;

/// `new ParametricGeometry( func, slices, stacks )` — the surface `func( u, v
/// )` over `0..=1` in both parameters. See
/// [`parametric_functions`](super::parametric_functions) for some.
pub fn parametric_geometry(
    func: impl Fn(f64, f64) -> Vector3,
    slices: usize,
    stacks: usize,
) -> BufferGeometry {
    let mut indices = Vec::new();
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();

    for i in 0..=stacks {
        let v = i as f64 / stacks as f64;
        for j in 0..=slices {
            let u = j as f64 / slices as f64;

            let p0 = func(u, v);
            push_vector3(&mut vertices, &p0);

            // approximate tangent vectors via finite differences
            let mut pu = Vector3::default();
            if u - EPS >= 0.0 {
                pu.sub_vectors(&p0, &func(u - EPS, v));
            } else {
                pu.sub_vectors(&func(u + EPS, v), &p0);
            }
            let mut pv = Vector3::default();
            if v - EPS >= 0.0 {
                pv.sub_vectors(&p0, &func(u, v - EPS));
            } else {
                pv.sub_vectors(&func(u, v + EPS), &p0);
            }
            push_vector3(&mut normals, &pu.crossed(&pv).normalized());

            uvs.extend([u as f32, v as f32]);
        }
    }

    let slice_count = slices + 1;
    for i in 0..stacks {
        for j in 0..slices {
            let a = (i * slice_count + j) as u32;
            let b = a + 1;
            let d = ((i + 1) * slice_count + j) as u32;
            let c = d + 1;
            indices.extend([a, b, d, b, c, d]);
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_index(&indices);
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    geometry.set_attribute("uv", BufferAttribute::new(uvs, 2));
    geometry
}

/// `new ParametricGeometry()` with three.js's defaults: the surface
/// `( u, v, cos( u ) sin( v ) )` in 8 by 8 segments.
pub fn parametric_geometry_default() -> BufferGeometry {
    parametric_geometry(
        |u, v| Vector3::new(u, v, u.cos() * v.sin()),
        DEFAULT_SEGMENTS,
        DEFAULT_SEGMENTS,
    )
}
