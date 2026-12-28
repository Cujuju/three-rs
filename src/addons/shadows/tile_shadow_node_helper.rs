//! Port of `three.js/examples/jsm/tsl/shadows/TileShadowNodeHelper.js`.

use std::rc::Rc;

use crate::core::ObjectRef;
use crate::geometries::plane_geometry;
use crate::helpers::CameraHelper;
use crate::lights::ShadowCamera;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Matrix4;
use crate::nodes::tsl::{
    float, int, position_local, screen_size, shadow_map_compare_layer, uv, vec2_join, vec3,
    vec4_join,
};
use crate::nodes::NodeRef;
use crate::objects::{Group, Mesh};

use super::TileShadowNode;

/// `new TileShadowNodeHelper( tileShadowNode )`: draws each tile's map in the
/// corner of the screen and its shadow camera's frustum in the scene.
///
/// Add [`node`](Self::node) to the scene and call [`update`](Self::update)
/// after every render. It draws nothing before the first one, which is when
/// the tiles are made.
pub struct TileShadowNodeHelper {
    /// The `Group` itself.
    pub node: ObjectRef,
    /// `this.tileShadowNode`.
    pub tile_shadow_node: Rc<TileShadowNode>,
    /// `this._debugMeshes`: one display per tile.
    pub debug_meshes: Vec<ObjectRef>,
    /// `this._shadowCamHelpers`.
    pub shadow_cam_helpers: Vec<CameraHelper>,
    /// The projection each of them was last drawn from.
    projections: Vec<Matrix4>,
}

impl TileShadowNodeHelper {
    /// `new TileShadowNodeHelper( tileShadowNode )`.
    pub fn new(tile_shadow_node: &Rc<TileShadowNode>) -> Self {
        Self {
            node: Group::new(),
            tile_shadow_node: tile_shadow_node.clone(),
            debug_meshes: Vec::new(),
            shadow_cam_helpers: Vec::new(),
            projections: Vec::new(),
        }
    }

    /// The `vertexNode` that puts tile `i`'s display in the top left corner,
    /// left to right and top to bottom.
    fn display_position(&self, i: usize) -> NodeRef {
        let (tiles_x, tiles_y) = (
            self.tile_shadow_node.tiles_x(),
            self.tile_shadow_node.tiles_y(),
        );
        let col = (i % tiles_x) as f64;
        let row = (i / tiles_x) as f64;

        let aspect_ratio = screen_size().x().div(screen_size().y());
        let max_tiles = tiles_x.max(tiles_y) as f64;
        let display_size = float(0.8 / max_tiles);
        let margin = float(0.01);
        let corner_offset = float(0.05);

        let x_base = float(-1.0)
            .add(corner_offset.clone())
            .add(display_size.div(2.0).div(aspect_ratio.clone()))
            .add(float(col).mul(display_size.div(aspect_ratio.clone()).add(margin.clone())));
        let y_base = float(1.0)
            .sub(corner_offset)
            .sub(display_size.div(2.0))
            .sub(float(row).mul(display_size.add(margin)));

        let scaled_pos = vec2_join(vec![
            position_local().x().mul(display_size.div(aspect_ratio)),
            position_local().y().mul(display_size),
        ]);
        let final_pos = vec2_join(vec![scaled_pos.x().add(x_base), scaled_pos.y().add(y_base)]);
        vec4_join(vec![final_pos.x(), final_pos.y(), float(0.0), float(1.0)])
    }

    /// `init()`, for tile `i`.
    fn add_display(&mut self, i: usize) {
        let mut material = MeshBasicNodeMaterial::new();
        material.transparent = true;
        material.depth_test = false;
        material.depth_write = false;
        material.vertex_node = Some(self.display_position(i));

        let sampled_depth = shadow_map_compare_layer(
            self.tile_shadow_node.depth_texture(),
            uv().flip_y(),
            int(i as i64),
            float(0.9),
        );
        let tint = vec3(
            0.5 + (i % 3) as f64 * 0.16,
            0.5 + (i % 2) as f64 * 0.25,
            0.7 + (i % 4) as f64 * 0.075,
        );
        material.output_node = Some(vec4_join(vec![
            tint.mul(sampled_depth).saturate(),
            float(1.0),
        ]));

        let display = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
        {
            let mut object = display.borrow_mut();
            object.render_order = 9999999.0;
            object.frustum_culled = false;
        }
        self.node.add(&display);
        self.debug_meshes.push(display);
    }

    /// `update()`: makes the displays and the camera helpers the first time it
    /// finds the tiles, and moves the camera helpers to where the tiles are.
    pub fn update(&mut self) {
        for (i, light) in self.tile_shadow_node.lights().iter().enumerate() {
            let light = light.borrow();
            let shadow = light.light().and_then(|light| light.shadow.as_ref());
            let Some(ShadowCamera::Orthographic(camera)) = shadow.map(|s| &s.camera) else {
                continue;
            };
            if i == self.debug_meshes.len() {
                self.add_display(i);
                let helper = CameraHelper::new(camera);
                self.node.add(&helper.node);
                self.shadow_cam_helpers.push(helper);
                self.projections.push(camera.projection_matrix);
            }

            let helper = &self.shadow_cam_helpers[i];
            // Three updates it every frame. Its vertices depend on nothing but
            // the projection, so it would upload what the GPU already has.
            if self.projections[i] != camera.projection_matrix {
                helper.update(camera);
                self.projections[i] = camera.projection_matrix;
            }
            // Three's helper shares `camera.matrixWorld`.
            helper.node.borrow_mut().matrix = camera.object.matrix_world;
            helper.node.update_matrix_world(true);
        }
    }
}
