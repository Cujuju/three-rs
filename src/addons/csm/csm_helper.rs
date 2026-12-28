//! Port of `three.js/examples/jsm/csm/CSMHelper.js`.

use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::geometries::plane_geometry;
use crate::helpers::Box3Helper;
use crate::lights::ShadowCamera;
use crate::materials::{LineBasicNodeMaterial, MeshBasicNodeMaterial, Side};
use crate::math::{Box3, Color, Vector3};
use crate::objects::{Group, LineSegments, Mesh};

use super::CsmShadowNode;

/// `new CSMHelper( csm )` — draws the camera's shadowed frustum, the far
/// plane of each cascade and the box each cascade's shadow camera sees.
///
/// Add [`node`](Self::node) to the scene and call [`update`](Self::update)
/// every frame. It draws nothing before the light's first render, when three's
/// returns too.
pub struct CsmHelper {
    /// The `Group` itself.
    pub node: ObjectRef,
    /// `CSMHelper.csm`.
    pub csm: Rc<CsmShadowNode>,
    /// `CSMHelper.displayFrustum`. Call
    /// [`update_visibility`](Self::update_visibility) after changing it.
    pub display_frustum: bool,
    /// `CSMHelper.displayPlanes`. Call
    /// [`update_visibility`](Self::update_visibility) after changing it.
    pub display_planes: bool,
    /// `CSMHelper.displayShadowBounds`. Call
    /// [`update_visibility`](Self::update_visibility) after changing it.
    pub display_shadow_bounds: bool,
    /// `CSMHelper.frustumLines`.
    pub frustum_lines: ObjectRef,
    /// `CSMHelper.cascadeLines`.
    pub cascade_lines: Vec<Box3Helper>,
    /// `CSMHelper.cascadePlanes`.
    pub cascade_planes: Vec<ObjectRef>,
    /// `CSMHelper.shadowLines`: each group with the box helper it holds.
    pub shadow_lines: Vec<(ObjectRef, Box3Helper)>,
}

impl CsmHelper {
    /// `new CSMHelper( csm )`.
    pub fn new(csm: &Rc<CsmShadowNode>) -> Self {
        let node = Group::new();

        let mut geometry = BufferGeometry::new();
        #[rustfmt::skip]
        geometry.set_index(&[
            0, 1, 1, 2, 2, 3, 3, 0,
            4, 5, 5, 6, 6, 7, 7, 4,
            0, 4, 1, 5, 2, 6, 3, 7,
        ]);
        geometry.set_attribute("position", BufferAttribute::new(vec![0.0; 24], 3));
        let frustum_lines = LineSegments::new(
            Rc::new(geometry),
            LineBasicNodeMaterial::line(Color::from_hex(0xffffff)),
        );
        node.add(&frustum_lines);

        Self {
            node,
            csm: csm.clone(),
            display_frustum: true,
            display_planes: true,
            display_shadow_bounds: true,
            frustum_lines,
            cascade_lines: Vec::new(),
            cascade_planes: Vec::new(),
            shadow_lines: Vec::new(),
        }
    }

    /// `CSMHelper.updateVisibility()`: applies the `display_*` flags.
    pub fn update_visibility(&self) {
        for line in &self.cascade_lines {
            line.node.borrow_mut().visible = self.display_frustum;
        }
        for plane in &self.cascade_planes {
            plane.borrow_mut().visible = self.display_frustum && self.display_planes;
        }
        for (group, _) in &self.shadow_lines {
            group.borrow_mut().visible = self.display_shadow_bounds;
        }
        self.frustum_lines.borrow_mut().visible = self.display_frustum;
    }

    /// `CSMHelper.update()`: moves everything to where the cascades are.
    pub fn update(&mut self) {
        let csm = self.csm.clone();
        let (Some((position, quaternion, scale)), Some(main_frustum)) =
            (csm.camera_pose(), csm.main_frustum())
        else {
            return;
        };

        {
            let mut object = self.node.borrow_mut();
            object.position = position;
            object.set_rotation_from_quaternion(&quaternion);
            object.scale = scale;
        }
        self.node.update_matrix_world(true);

        while self.cascade_lines.len() < csm.cascades() {
            let cascade_line = Box3Helper::new(Box3::default(), Color::from_hex(0xffffff));

            let mut material = MeshBasicNodeMaterial::new();
            material.transparent = true;
            material.opacity = 0.1;
            material.depth_write = false;
            material.side = Side::Double;
            let cascade_plane = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);

            let shadow_line_group = Group::new();
            let shadow_line = Box3Helper::new(Box3::default(), Color::from_hex(0xffff00));
            shadow_line_group.add(&shadow_line.node);

            self.node.add(&cascade_line.node);
            self.node.add(&cascade_plane);
            self.node.add(&shadow_line_group);

            self.cascade_lines.push(cascade_line);
            self.cascade_planes.push(cascade_plane);
            self.shadow_lines.push((shadow_line_group, shadow_line));
        }

        for (i, (frustum, light)) in csm.frustums().iter().zip(csm.lights()).enumerate() {
            let light = light.borrow();
            let shadow = light.light().and_then(|light| light.shadow.as_ref());
            let Some(ShadowCamera::Orthographic(shadow_cam)) = shadow.map(|s| &s.camera) else {
                continue;
            };
            let far_verts = &frustum.vertices.far;

            let cascade_line = &mut self.cascade_lines[i];
            cascade_line.box3.min = far_verts[2];
            cascade_line.box3.max = far_verts[0];
            cascade_line.box3.max.z += 1e-4;

            {
                let mut plane = self.cascade_planes[i].borrow_mut();
                let mut middle = Vector3::default();
                middle
                    .add_vectors(&far_verts[0], &far_verts[2])
                    .multiply_scalar(0.5);
                plane.position = middle;
                let mut size = Vector3::default();
                size.sub_vectors(&far_verts[0], &far_verts[2]);
                size.z = 1e-4;
                plane.scale = size;
            }

            let (group, shadow_line) = &mut self.shadow_lines[i];
            self.node.remove(group);
            {
                let mut object = group.borrow_mut();
                object.position = shadow_cam.object.position;
                object.set_rotation_from_quaternion(&shadow_cam.object.quaternion);
                object.scale = shadow_cam.object.scale;
            }
            group.update_matrix_world(true);
            self.node.attach(group);

            // `Box3Helper.updateMatrixWorld()` runs in the scene's traversal in
            // three; see `Box3Helper`.
            shadow_line.box3.min =
                Vector3::new(shadow_cam.bottom, shadow_cam.left, -shadow_cam.far);
            shadow_line.box3.max = Vector3::new(shadow_cam.top, shadow_cam.right, -shadow_cam.near);
            shadow_line.update_matrix_world(false);
            cascade_line.update_matrix_world(false);
        }

        let near_verts = &main_frustum.vertices.near;
        let far_verts = &main_frustum.vertices.far;
        let corners = [
            far_verts[0],
            far_verts[3],
            far_verts[2],
            far_verts[1],
            near_verts[0],
            near_verts[3],
            near_verts[2],
            near_verts[1],
        ];
        let mut lines = self.frustum_lines.borrow_mut();
        let geometry = lines.line_mut().map(|line| &mut line.geometry);
        if let Some(position) = geometry
            .map(Rc::make_mut)
            .and_then(|geometry| geometry.get_attribute_mut("position"))
        {
            for (i, v) in corners.iter().enumerate() {
                position.set_xyz(i, v.x, v.y, v.z);
            }
            position.set_needs_update();
        }
    }
}
