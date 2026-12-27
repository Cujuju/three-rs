//! Port of `three.js/examples/jsm/helpers/`: `LightProbeGridHelper.js`, and
//! `LightProbeHelperGPU.js`, which r188 reduced to a stub when it removed
//! `LightProbe` from the renderers.

use std::rc::Rc;

use crate::addons::lighting::LightProbeGrid;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::geometries::sphere_geometry;
use crate::lights::evaluate_grid_irradiance;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Matrix4;
use crate::nodes::node::Type;
use crate::nodes::tsl::{attribute, float, normal_world, texture_3d, uniform_value, vec4_join};
use crate::objects::{InstancedBufferAttribute, InstancedMesh, Mesh};
use crate::utils::warn_once;

/// `class LightProbeHelper extends Mesh`. It used to draw a sphere shaded by
/// a probe's irradiance; since three.js r188 it is an empty, invisible mesh
/// that keeps the two fields.
#[deprecated(
    note = "three.js r188 removed `LightProbeHelper`; it draws nothing, as does the `LightProbe` \
            it stood for"
)]
pub struct LightProbeHelper {
    /// The `Mesh` itself, `visible = false`.
    pub node: ObjectRef,
    /// `this.lightProbe`.
    pub light_probe: ObjectRef,
    /// `this.size`.
    pub size: f64,
}

#[allow(deprecated)] // the deprecated type's own methods
impl LightProbeHelper {
    /// `new LightProbeHelper( lightProbe, size = 1 )`.
    pub fn new(light_probe: &ObjectRef, size: f64) -> Self {
        warn_once(
            "LightProbeHelper: \"LightProbeHelper\" has been removed. Use \
             \"LightProbeGridHelper\" instead.",
        );

        // `super()` — `Mesh`'s own default geometry and material.
        let node = Mesh::new(Rc::new(BufferGeometry::new()), MeshBasicNodeMaterial::new());
        {
            let mut object = node.borrow_mut();
            object.object_type = "LightProbeHelper";
            object.visible = false;
        }

        Self {
            node,
            light_probe: light_probe.clone(),
            size,
        }
    }
}

/// `class LightProbeGridHelper extends InstancedMesh`: a sphere at each probe
/// of a [`LightProbeGrid`], shaded with the irradiance the probe holds.
pub struct LightProbeGridHelper {
    /// The `InstancedMesh` itself: what is added to the scene and hidden.
    pub node: ObjectRef,
    /// `this.probes`; call [`update`](Self::update) after changing it.
    pub probes: LightProbeGrid,
    sphere_size: f64,
}

impl LightProbeGridHelper {
    /// `new LightProbeGridHelper( probes )`, with spheres of radius 0.12.
    pub fn new(probes: &LightProbeGrid) -> Self {
        Self::with_sphere_size(probes, 0.12)
    }

    /// `new LightProbeGridHelper( probes, sphereSize )`.
    pub fn with_sphere_size(probes: &LightProbeGrid, sphere_size: f64) -> Self {
        let node = InstancedMesh::new(
            Rc::new(BufferGeometry::new()),
            MeshBasicNodeMaterial::new(),
            0,
        );
        node.borrow_mut().object_type = "LightProbeGridHelper";
        let helper = Self {
            node,
            probes: probes.clone(),
            sphere_size,
        };
        helper.update();
        helper
    }

    /// `update()`: places the spheres on the probes of
    /// [`probes`](Self::probes) and shades them from its atlas. Needed after
    /// changing `probes` or moving the grid; a new bake into the same grid
    /// shows by itself.
    ///
    /// Three keeps one material and swaps the texture its node names. A
    /// texture node is fixed to its texture here, so the material is made
    /// again.
    pub fn update(&self) {
        let (nx, ny, nz) = self.probes.resolution();
        let count = (nx * ny * nz) as usize;

        let mut uvw = Vec::with_capacity(count * 3);
        let mut matrices = Vec::with_capacity(count);
        for iz in 0..nz {
            for iy in 0..ny {
                for ix in 0..nx {
                    // Texel centers, as `LightProbeGridNode` maps them.
                    for (index, side) in [(ix, nx), (iy, ny), (iz, nz)] {
                        uvw.push(((f64::from(index) + 0.5) / f64::from(side)) as f32);
                    }
                    let position = self.probes.get_probe_position(ix, iy, iz);
                    let mut matrix = Matrix4::identity();
                    matrix.make_translation(position.x, position.y, position.z);
                    matrices.push(matrix);
                }
            }
        }

        let mut geometry = sphere_geometry(self.sphere_size, 16, 16);
        geometry.set_attribute("instanceUVW", BufferAttribute::new_instanced(uvw, 3));

        let resolution = uniform_value(Type::Vec3, vec![nx.into(), ny.into(), nz.into()]);
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(vec4_join(vec![
            evaluate_grid_irradiance(
                &texture_3d(&self.probes.texture(), float(0.0)),
                attribute("instanceUVW", Type::Vec3),
                resolution,
                normal_world(),
            ),
            float(1.0),
        ]));

        let mut object = self.node.borrow_mut();
        let mesh = object
            .payload
            .instanced_mesh_mut()
            .expect("three-rs: the helper's node is the InstancedMesh it was made as");
        mesh.mesh.geometry = Rc::new(geometry);
        mesh.mesh.material = Some(material);
        if mesh.count != count {
            mesh.count = count;
            mesh.instance_matrix = InstancedBufferAttribute::new(vec![0.0; count * 16], 16);
        }
        for (index, matrix) in matrices.iter().enumerate() {
            mesh.set_matrix_at(index, matrix);
        }
        mesh.bounding_sphere = None;
    }
}
