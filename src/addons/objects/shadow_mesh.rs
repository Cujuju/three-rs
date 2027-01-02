//! Port of `three.js/examples/jsm/objects/ShadowMesh.js`.

use crate::core::ObjectRef;
use crate::materials::{MeshBasicNodeMaterial, StencilFunc, StencilOp};
use crate::math::{Color, Matrix4, Plane, Vector4};
use crate::objects::Mesh;
use crate::Error;

/// How dark the shadow is over the plane it falls on.
const SHADOW_OPACITY: f64 = 0.6;

/// `new ShadowMesh( mesh )` — a flat, stencilled copy of `mesh` that
/// [`update`](Self::update) projects onto a plane, as a cheap hard shadow.
///
/// Add [`node`](Self::node) to the scene root and call `update` whenever the
/// mesh, the plane or the light moves. The stencil test keeps overlapping
/// triangles from darkening twice, so the renderer needs a stencil buffer.
pub struct ShadowMesh {
    /// The `Mesh` itself.
    pub node: ObjectRef,
    /// The mesh casting the shadow; three.js keeps its `matrixWorld`.
    pub mesh: ObjectRef,
}

impl ShadowMesh {
    /// `ShadowMesh.isShadowMesh`.
    pub const IS_SHADOW_MESH: bool = true;

    /// `new ShadowMesh( mesh )`, sharing `mesh`'s geometry.
    ///
    /// # Errors
    ///
    /// [`Error::Addon`] when `mesh` has no geometry.
    pub fn new(mesh: &ObjectRef) -> Result<Self, Error> {
        let geometry = mesh
            .borrow()
            .geometry()
            .cloned()
            .ok_or_else(|| Error::Addon {
                name: "ShadowMesh",
                reason: "the object has no geometry.".into(),
            })?;
        let material = MeshBasicNodeMaterial {
            color: Color::from_hex(0x000000),
            transparent: true,
            opacity: SHADOW_OPACITY,
            depth_write: false,
            stencil_write: true,
            stencil_func: StencilFunc::Equal,
            stencil_ref: 0,
            stencil_z_pass: StencilOp::Increment,
            ..MeshBasicNodeMaterial::new()
        };

        let node = Mesh::new(geometry, material);
        {
            let mut object = node.borrow_mut();
            object.frustum_culled = false;
            object.matrix_auto_update = false;
        }

        Ok(Self {
            node,
            mesh: mesh.clone(),
        })
    }

    /// `update( plane, lightPosition4D )` — flattens the mesh onto `plane`,
    /// away from the light. `w` is 1 for a point light and near 0 for a
    /// directional one. Reads the mesh's world matrix as it stands.
    pub fn update(&self, plane: &Plane, light_position_4d: &Vector4) {
        // Based on https://www.opengl.org/archives/resources/features/StencilTalk/tsld021.htm
        let light = light_position_4d.to_array();
        let plane = [
            plane.normal.x,
            plane.normal.y,
            plane.normal.z,
            -plane.constant,
        ];
        let dot =
            plane[0] * light[0] + plane[1] * light[1] + plane[2] * light[2] + plane[3] * light[3];

        let mut shadow_matrix = Matrix4::identity();
        for (column, p) in plane.iter().enumerate() {
            for (row, l) in light.iter().enumerate() {
                let diagonal = if row == column { dot } else { 0.0 };
                shadow_matrix.elements[column * 4 + row] = diagonal - l * p;
            }
        }

        let mesh_matrix = self.mesh.borrow().matrix_world;
        self.node
            .borrow_mut()
            .matrix
            .multiply_matrices(&shadow_matrix, &mesh_matrix);
    }
}
