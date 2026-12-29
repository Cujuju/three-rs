//! Base Material behavior shared by the node material variants.
use std::cell::OnceCell;
use std::rc::Rc;

use serde_json::{json, Value};

use super::{BlendEquation, BlendFactor, MeshBasicNodeMaterial, Side};
use crate::core::EventDispatcher;
use crate::math::{math_utils::generate_uuid, ColorSpace};

/// Per-object state. Renderer snapshots clone materials on every draw, so
/// allocate only when a caller needs a UUID or subscribes to events.
#[derive(Debug, Default)]
pub struct MaterialObject {
    // Share a lazy UUID across render snapshots without allocating on ordinary clones.
    uuid: OnceCell<Rc<OnceCell<String>>>,
    events: OnceCell<Box<EventDispatcher>>,
}

impl Clone for MaterialObject {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl MaterialObject {
    /// Stable for this object, independent of the renderer's numeric key.
    pub fn uuid(&self) -> &str {
        self.uuid
            .get_or_init(Rc::default)
            .get_or_init(generate_uuid)
    }

    pub(crate) fn set_uuid(&mut self, uuid: String) {
        self.uuid = OnceCell::from(Rc::new(OnceCell::from(uuid)));
    }

    /// Material's EventDispatcher, including the `dispose` notification.
    pub fn events(&self) -> &EventDispatcher {
        self.events.get_or_init(Box::default)
    }

    pub(super) fn dispatch_dispose(&self) {
        if let Some(events) = self.events.get() {
            events.dispatch_event("dispose", &mut ());
        }
    }
}

impl MeshBasicNodeMaterial {
    /// A renderer copy represents the same object in node update callbacks.
    pub(crate) fn snapshot(&self) -> Self {
        let mut copy = self.clone();
        copy.object.uuid = OnceCell::from(self.object.uuid.get_or_init(Rc::default).clone());
        copy
    }

    /// Export the base `Material` as in r187 Material.toJSON. The result
    /// describes only shared state, excluding subclass fields, maps and node graphs.
    pub fn to_material_json(&self) -> Value {
        let mut data = json!({
            "metadata": {"version": 4.7, "type": "Material", "generator": "Material.toJSON"},
            "uuid": self.object.uuid(),
            "type": "Material",
        });
        data["blending"] = self.blending.json_constant().into();
        data["side"] = self.side.json_constant().into();
        data["shadowSide"] = self.shadow_side.map(Side::json_constant).into();
        data["vertexColors"] = self.vertex_colors.into();
        data["opacity"] = self.opacity.into();
        data["transparent"] = self.transparent.into();
        data["blendSrc"] = self.blend_src.json_constant().into();
        data["blendDst"] = self.blend_dst.json_constant().into();
        data["blendEquation"] = self.blend_equation.json_constant().into();
        data["blendSrcAlpha"] = self.blend_src_alpha.map(BlendFactor::json_constant).into();
        data["blendDstAlpha"] = self.blend_dst_alpha.map(BlendFactor::json_constant).into();
        data["blendEquationAlpha"] = self
            .blend_equation_alpha
            .map(BlendEquation::json_constant)
            .into();
        data["blendColor"] = self.blend_color.get_hex(ColorSpace::Srgb).into();
        data["blendAlpha"] = self.blend_alpha.into();
        data["depthFunc"] = self.depth_func.json_constant().into();
        data["depthTest"] = self.depth_test.into();
        data["depthWrite"] = self.depth_write.into();
        data["colorWrite"] = self.color_write.into();
        data["clipIntersection"] = self.clip_intersection.into();
        data["clipShadows"] = self.clip_shadows.into();
        data["stencilWriteMask"] = self.stencil_write_mask.into();
        data["stencilFunc"] = self.stencil_func.json_constant().into();
        data["stencilRef"] = self.stencil_ref.into();
        data["stencilFuncMask"] = self.stencil_func_mask.into();
        data["stencilFail"] = self.stencil_fail.json_constant().into();
        data["stencilZFail"] = self.stencil_z_fail.json_constant().into();
        data["stencilZPass"] = self.stencil_z_pass.json_constant().into();
        data["stencilWrite"] = self.stencil_write.into();
        data["polygonOffset"] = self.polygon_offset.into();
        data["polygonOffsetFactor"] = self.polygon_offset_factor.into();
        data["polygonOffsetUnits"] = self.polygon_offset_units.into();
        data["dithering"] = self.dithering.into();
        data["alphaTest"] = self.alpha_test.into();
        data["alphaHash"] = self.alpha_hash.into();
        data["alphaToCoverage"] = self.alpha_to_coverage.into();
        data["premultipliedAlpha"] = self.premultiplied_alpha.into();
        data["forceSinglePass"] = self.force_single_pass.into();
        data["allowOverride"] = self.allow_override.into();
        data["visible"] = self.visible.into();
        data["toneMapped"] = self.tone_mapped.into();
        data["name"] = self.name.as_ref().into();

        // Object.keys(userData).length > 0, including array and string keys.
        let has_keys = match self.user_data.as_ref() {
            Value::Object(map) => !map.is_empty(),
            Value::Array(values) => !values.is_empty(),
            Value::String(text) => !text.is_empty(),
            _ => false,
        };
        if has_keys {
            data["userData"] = self.user_data.as_ref().clone();
        }
        data
    }
}
