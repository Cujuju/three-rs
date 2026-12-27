//! Ports of `three.js/examples/jsm/helpers/`: `RectAreaLightHelper.js`, and
//! `LightProbeHelperGPU.js`, which r188 reduced to a stub when it removed
//! `LightProbe` from the renderers.

use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::{LineBasicNodeMaterial, MeshBasicNodeMaterial, Side};
use crate::math::{Color, Matrix4, Vector3};
use crate::objects::{Line, Mesh};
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

/// `class RectAreaLightHelper extends Line` — the light's outline, and under
/// it a panel in the light's colour that shows only from the side the light
/// shines towards. Add it to the scene, not to the light.
///
/// # The `updateMatrixWorld` override
///
/// Three takes the size, colour and pose from the light in an
/// `updateMatrixWorld()` override, which the port's traversal cannot call, so
/// it is [`update_matrix_world`](Self::update_matrix_world) here, as for the
/// helpers of [`crate::helpers`]. `new` runs it once; call it again after the
/// light moves or changes, before the render. It writes both world matrices
/// itself, and `matrix_world_auto_update` is off so that the scene's own
/// update leaves them alone.
pub struct RectAreaLightHelper {
    /// The `Line` itself, with the panel `Mesh` as its one child.
    pub node: ObjectRef,
    /// `this.light`.
    pub light: ObjectRef,
    /// `this.color` — `None` follows the light's colour times its intensity.
    pub color: Option<Color>,
}

impl RectAreaLightHelper {
    /// `new RectAreaLightHelper( light, color )`.
    ///
    /// # Panics
    ///
    /// If `light` is not a light.
    pub fn new(light: &ObjectRef, color: Option<Color>) -> Self {
        let geometry = |positions: Vec<f32>| {
            let mut geometry = BufferGeometry::new();
            geometry.set_attribute("position", BufferAttribute::new(positions, 3));
            geometry.compute_bounding_sphere();
            Rc::new(geometry)
        };

        let mut material = LineBasicNodeMaterial::line(Color::new(1.0, 1.0, 1.0));
        material.fog = false;
        let node = Line::new(
            geometry(vec![
                1.0, 1.0, 0.0, -1.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0,
            ]),
            material,
        );

        let mut material = MeshBasicNodeMaterial::new();
        material.side = Side::Back;
        material.fog = false;
        let panel = Mesh::new(
            geometry(vec![
                1.0, 1.0, 0.0, -1.0, 1.0, 0.0, -1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, -1.0, 0.0,
                1.0, -1.0, 0.0,
            ]),
            material,
        );
        node.add(&panel);

        node.borrow_mut().object_type = "RectAreaLightHelper";
        for object in [&node, &panel] {
            object.borrow_mut().matrix_world_auto_update = false;
        }

        let helper = Self {
            node,
            light: light.clone(),
            color,
        };
        helper.update_matrix_world();
        helper
    }

    /// `updateMatrixWorld()`. The light's own world matrix is brought up to
    /// date first: three's traversal has already passed the light, which the
    /// page adds before its helper.
    pub fn update_matrix_world(&self) {
        self.light.update_world_matrix(true, false);

        let (width, height, light_color, light_matrix) = {
            let light = self.light.borrow();
            let state = light
                .light()
                .expect("three-rs: a RectAreaLightHelper's light is a light");
            (
                state.width,
                state.height,
                state.color_intensity(),
                light.matrix_world,
            )
        };

        let color = self.color.unwrap_or_else(|| {
            let c = light_color;
            // prevent hue shift
            let max = c.r.max(c.g).max(c.b);
            if max > 1.0 {
                let k = 1.0 / max;
                Color::new(c.r * k, c.g * k, c.b * k)
            } else {
                c
            }
        });

        // ignore world scale on light
        let scale = Vector3::new(0.5 * width, 0.5 * height, 1.0);
        let mut matrix_world = Matrix4::identity();
        matrix_world
            .extract_rotation(&light_matrix)
            .scale(&scale)
            .copy_position(&light_matrix);

        self.node.borrow_mut().scale = scale;
        let mut line = self.node.borrow_mut();
        line.matrix_world = matrix_world;
        if let Some(material) = line.payload.line_mut().and_then(|l| l.material.as_mut()) {
            material.color = color;
        }
        let mut panel = line.children[0].borrow_mut();
        panel.matrix_world = matrix_world;
        if let Some(material) = panel
            .payload
            .mesh_mut()
            .and_then(|mesh| mesh.material.as_mut())
        {
            material.color = color;
        }
    }
}
