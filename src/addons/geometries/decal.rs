//! Port of `three.js/examples/jsm/geometries/DecalGeometry.js`.

use crate::addons::geometry_access::{corner_vertices, cpu_attribute, push_vector3};
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::math::{Euler, Matrix3, Matrix4, Vector3};

/// `DecalVertex`, in projector space.
#[derive(Clone, Copy)]
struct DecalVertex {
    position: Vector3,
    normal: Option<Vector3>,
}

/// `new DecalGeometry( mesh, position, orientation, size )` — the part of
/// `mesh`'s surface inside the box of `size` at `position`, with uvs across
/// the box's xy plane.
///
/// Reads the mesh's current `matrixWorld`, as three.js does: call
/// [`ObjectRef::update_matrix_world`] first if the mesh has moved. The result
/// is in world space. Empty when `mesh` has no positions the CPU can read.
pub fn decal_geometry(
    mesh: &ObjectRef,
    position: &Vector3,
    orientation: &Euler,
    size: &Vector3,
) -> BufferGeometry {
    let mut projector_matrix = Matrix4::identity();
    projector_matrix
        .make_rotation_from_euler(orientation)
        .set_position(position.x, position.y, position.z);

    let mut decal_vertices = projected_vertices(mesh, &projector_matrix);
    for plane in [
        Vector3::new(1.0, 0.0, 0.0),
        Vector3::new(-1.0, 0.0, 0.0),
        Vector3::new(0.0, 1.0, 0.0),
        Vector3::new(0.0, -1.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(0.0, 0.0, -1.0),
    ] {
        decal_vertices = clip_geometry(&decal_vertices, &plane, size);
    }

    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    for mut vertex in decal_vertices {
        // still in projector space
        uvs.extend([
            (0.5 + vertex.position.x / size.x) as f32,
            (0.5 + vertex.position.y / size.y) as f32,
        ]);
        push_vector3(
            &mut vertices,
            vertex.position.apply_matrix4(&projector_matrix),
        );
        if let Some(normal) = &vertex.normal {
            push_vector3(&mut normals, normal);
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_attribute("uv", BufferAttribute::new(uvs, 2));
    if !normals.is_empty() {
        geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    }
    geometry
}

/// The mesh's triangle corners in projector space, their normals in world
/// space.
fn projected_vertices(mesh: &ObjectRef, projector_matrix: &Matrix4) -> Vec<DecalVertex> {
    let mesh = mesh.borrow();
    let Some(geometry) = mesh.geometry() else {
        return Vec::new();
    };
    let (Some(position), Some(corners)) = (
        cpu_attribute(geometry, "position"),
        corner_vertices(geometry),
    ) else {
        return Vec::new();
    };
    let normals = cpu_attribute(geometry, "normal");

    let mut normal_matrix = Matrix3::identity();
    normal_matrix.get_normal_matrix(&mesh.matrix_world);
    let mut projector_matrix_inverse = *projector_matrix;
    projector_matrix_inverse.invert();

    corners
        .into_iter()
        .map(|i| {
            let mut position = position.get_vector3(i);
            position
                .apply_matrix4(&mesh.matrix_world)
                .apply_matrix4(&projector_matrix_inverse);
            DecalVertex {
                position,
                normal: normals.map(|normals| {
                    let mut normal = normals.get_vector3(i);
                    normal.apply_normal_matrix(&normal_matrix);
                    normal
                }),
            }
        })
        .collect()
}

/// `clipGeometry()`: each triangle cut by one side of the box.
fn clip_geometry(in_vertices: &[DecalVertex], plane: &Vector3, size: &Vector3) -> Vec<DecalVertex> {
    let mut out_vertices = Vec::new();
    let s = 0.5 * size.dot(plane).abs();
    let clip = |v0: &DecalVertex, v1: &DecalVertex| clip(v0, v1, plane, s);

    for triangle in in_vertices.as_chunks::<3>().0 {
        let [v1, v2, v3] = triangle;
        let outside = triangle.map(|v| v.position.dot(plane) - s > 0.0);

        match outside {
            [false, false, false] => out_vertices.extend(triangle),

            // one vertex outside: a quad is left
            [true, false, false] => {
                let (v4, v5) = (clip(v1, v2), clip(v1, v3));
                out_vertices.extend([*v2, *v3, v4, v5, v4, *v3]);
            }
            [false, true, false] => {
                let (v4, v5) = (clip(v2, v1), clip(v2, v3));
                out_vertices.extend([v4, *v3, *v1, *v3, v4, v5]);
            }
            [false, false, true] => {
                let (v4, v5) = (clip(v3, v1), clip(v3, v2));
                out_vertices.extend([*v1, *v2, v4, v5, v4, *v2]);
            }

            // two vertices outside: a smaller triangle is left
            [false, true, true] => out_vertices.extend([*v1, clip(v1, v2), clip(v1, v3)]),
            [true, false, true] => out_vertices.extend([*v2, clip(v2, v3), clip(v2, v1)]),
            [true, true, false] => out_vertices.extend([*v3, clip(v3, v1), clip(v3, v2)]),

            [true, true, true] => {}
        }
    }
    out_vertices
}

/// `clip()`: where the segment crosses the plane.
fn clip(v0: &DecalVertex, v1: &DecalVertex, plane: &Vector3, s: f64) -> DecalVertex {
    let d0 = v0.position.dot(plane) - s;
    let d1 = v1.position.dot(plane) - s;
    let s0 = d0 / (d0 - d1);

    let mix = |a: &Vector3, b: &Vector3| {
        let mut target = Vector3::default();
        target.lerp_vectors(a, b, s0);
        target
    };
    DecalVertex {
        position: mix(&v0.position, &v1.position),
        normal: v0
            .normal
            .zip(v1.normal)
            .map(|(normal0, normal1)| mix(&normal0, &normal1)),
    }
}
