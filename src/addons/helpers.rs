//! Light probe, area light, octree, vertex normal and tangent helpers from three.js.

mod octree_helper;

pub use octree_helper::OctreeHelper;

mod vertex_helpers;

pub use vertex_helpers::{VertexNormalsHelper, VertexTangentsHelper};

use std::cell::Cell;
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::geometries::sphere_geometry;
use crate::materials::{LineBasicNodeMaterial, MeshBasicNodeMaterial, Side};
use crate::math::{Color, Vector3};
use crate::nodes::tsl::{
    float, get_sh_irradiance_at, normal_world, uniform, uniform_array_live, vec4_join,
};
use crate::nodes::{Type, UniformGroup, UniformSource};
use crate::objects::{Line, Mesh};

/// `class LightProbeHelper extends Mesh` — a sphere shaded by nothing but a
/// [`LightProbe`](crate::lights::LightProbe)'s irradiance, divided by π:
/// what a white Lambertian ball lit by the probe alone would look like.
///
/// `sh` and `intensity` are live, as three's `onBeforeRender()` makes them —
/// the uniforms read the probe each draw — so changing the probe changes the
/// helper. The position and scale half of `onBeforeRender()` is the
/// [`on_before_render`](crate::core::Object3D::on_before_render) the
/// constructor installs on [`node`](Self::node), so the helper follows the
/// probe by itself; the constructor also runs it once, as three's does.
pub struct LightProbeHelper {
    /// The `Mesh` itself.
    pub node: ObjectRef,
    /// `this.lightProbe`.
    pub light_probe: ObjectRef,
    /// `this.size` — the sphere's radius. The installed hook reads its own
    /// copy, which [`update`](Self::update) refreshes: after changing this,
    /// call `update()` once.
    pub size: f64,
    /// The installed hook's copy of `size`.
    hook_size: std::rc::Rc<std::cell::Cell<f64>>,
}

impl LightProbeHelper {
    /// `new LightProbeHelper( lightProbe, size = 1 )`.
    ///
    /// # Panics
    ///
    /// When the helper draws after `light_probe` was dropped, or if
    /// `light_probe` is not a light.
    pub fn new(light_probe: &ObjectRef, size: f64) -> Self {
        let probe = light_probe.downgrade();
        let sh = uniform_array_live(9, move || {
            let probe = probe
                .upgrade()
                .expect("three-rs: a LightProbeHelper outlived its probe");
            let object = probe.borrow();
            let light = object
                .light()
                .expect("three-rs: LightProbeHelper wants a light");
            light
                .sh
                .coefficients
                .iter()
                .flat_map(|c| [c.x, c.y, c.z, 0.0])
                .collect()
        });
        let probe = light_probe.downgrade();
        let intensity = uniform(
            UniformSource::Live(crate::nodes::node::LiveValue::new(move || {
                let probe = probe
                    .upgrade()
                    .expect("three-rs: a LightProbeHelper outlived its probe");
                let object = probe.borrow();
                let light = object
                    .light()
                    .expect("three-rs: LightProbeHelper wants a light");
                vec![light.light.intensity]
            })),
            Type::F32,
            UniformGroup::Object,
            None,
        );

        let reciprocal_pi = float(std::f64::consts::FRAC_1_PI);

        let irradiance = get_sh_irradiance_at(normal_world(), &sh);
        let outgoing_light = reciprocal_pi.mul(irradiance).mul(intensity);

        let mut material = MeshBasicNodeMaterial::new();
        material.fragment_node = Some(vec4_join(vec![outgoing_light, float(1.0)]));

        let geometry = std::rc::Rc::new(sphere_geometry(1.0, 32, 16));
        let node = Mesh::new(geometry, material);
        node.borrow_mut().object_type = "LightProbeHelper";

        let probe = light_probe.downgrade();
        let hook_size = std::rc::Rc::new(std::cell::Cell::new(size));
        let shared_size = hook_size.clone();
        node.borrow_mut()
            .set_on_before_render(move |node, _renderer, _scene, _camera, _group| {
                if let Some(probe) = probe.upgrade() {
                    let position = probe.borrow().position;
                    let size = shared_size.get();
                    let mut object = node.borrow_mut();
                    object.position = position;
                    object.scale.set(size, size, size);
                }
            });

        let helper = Self {
            node,
            light_probe: light_probe.clone(),
            size,
            hook_size,
        };
        helper.update();
        helper
    }

    /// `onBeforeRender()`'s transform half, run by hand: the helper sits where
    /// the probe is, scaled to [`size`](Self::size). The renderer runs the
    /// same thing before every draw of the helper, so this is only needed to
    /// place it outside a render, or to apply a changed `size`.
    pub fn update(&self) {
        self.hook_size.set(self.size);
        let position = self.light_probe.borrow().position;
        let mut object = self.node.borrow_mut();
        object.position = position;
        object.scale.set(self.size, self.size, self.size);
    }
}

/// `class RectAreaLightHelper extends Line` — the outline of a
/// [`RectAreaLight`](crate::lights::RectAreaLight), with a child mesh filling
/// its back. Add it as a child of the light: `light.add( &helper.node )`.
///
/// Its size and colour follow the light on every world-matrix update, the
/// renderer's included. The light's world scale is ignored, as its lighting
/// ignores it.
pub struct RectAreaLightHelper {
    /// The `Line` itself.
    pub node: ObjectRef,
    /// `RectAreaLightHelper.light`.
    pub light: ObjectRef,
    /// `RectAreaLightHelper.color`: `None` follows the light's colour times its
    /// intensity, scaled down to fit in `[0, 1]`.
    pub color: Rc<Cell<Option<Color>>>,
}

impl RectAreaLightHelper {
    /// `new RectAreaLightHelper( light, color )`.
    ///
    /// # Panics
    ///
    /// On a world-matrix update, if `light` is not a light.
    pub fn new(light: &ObjectRef, color: Option<Color>) -> Self {
        let geometry = |positions: Vec<f32>| {
            let mut geometry = BufferGeometry::new();
            geometry.set_attribute("position", BufferAttribute::new(positions, 3));
            // `computeBoundingSphere()`: the port computes bounds on demand.
            Rc::new(geometry)
        };

        #[rustfmt::skip]
        let outline = vec![
            1.0, 1.0, 0.0,  -1.0, 1.0, 0.0,  -1.0, -1.0, 0.0,  1.0, -1.0, 0.0,  1.0, 1.0, 0.0,
        ];
        // `new LineBasicMaterial( { fog: false } )`.
        let mut line_material = LineBasicNodeMaterial::line(Color::from_hex(0xffffff));
        line_material.fog = false;
        let node = Line::new(geometry(outline), line_material);

        #[rustfmt::skip]
        let fill = vec![
            1.0, 1.0, 0.0,  -1.0, 1.0, 0.0,  -1.0, -1.0, 0.0,
            1.0, 1.0, 0.0,  -1.0, -1.0, 0.0,  1.0, -1.0, 0.0,
        ];
        // `new MeshBasicMaterial( { side: BackSide, fog: false } )`.
        let fill_material = MeshBasicNodeMaterial {
            side: Side::Back,
            fog: false,
            ..MeshBasicNodeMaterial::new()
        };
        node.add(&Mesh::new(geometry(fill), fill_material));

        let color = Rc::new(Cell::new(color));
        let shared_color = Rc::clone(&color);
        let weak_light = light.downgrade();
        {
            let mut object = node.borrow_mut();
            object.object_type = "RectAreaLightHelper";
            object.update_matrix_world_override = Some(Rc::new(move |node, _force| {
                if let Some(light) = weak_light.upgrade() {
                    follow_rect_area_light(node, &light, shared_color.get());
                }
            }));
        }

        Self {
            node,
            light: light.clone(),
            color,
        }
    }
}

/// `RectAreaLightHelper.updateMatrixWorld()`, which sets both world matrices
/// itself and never calls `super`.
fn follow_rect_area_light(node: &ObjectRef, light: &ObjectRef, color: Option<Color>) {
    let (scale, color, light_matrix_world) = {
        let object = light.borrow();
        let light = object
            .light()
            .expect("three-rs: RectAreaLightHelper wants a light");
        let color = color.unwrap_or_else(|| {
            let mut color = light.light.color;
            color.multiply_scalar(light.light.intensity);
            // prevent hue shift
            let max = color.r.max(color.g).max(color.b);
            if max > 1.0 {
                color.multiply_scalar(1.0 / max);
            }
            color
        });
        let scale = Vector3::new(0.5 * light.width, 0.5 * light.height, 1.0);
        (scale, color, object.matrix_world)
    };

    let matrix_world = {
        let mut object = node.borrow_mut();
        object.scale = scale;
        if let Some(material) = object.payload.material_mut() {
            material.color = color;
        }
        // ignore world scale on light
        object
            .matrix_world
            .extract_rotation(&light_matrix_world)
            .scale(&scale)
            .copy_position(&light_matrix_world);
        object.matrix_world
    };

    if let Some(fill) = node.children().first() {
        let mut fill = fill.borrow_mut();
        if let Some(material) = fill.payload.material_mut() {
            material.color = color;
        }
        fill.matrix_world = matrix_world;
    }
}
