//! Port of `three.js/examples/jsm/tsl/utils/GroundedSkybox.js` (r188): the
//! direction to look a cube map up with so that its lower half lies on the
//! ground instead of at infinity.
//!
//! The mesh class of the same name in `examples/jsm/objects/` is a different
//! file, and is not ported.

use crate::nodes::tsl::{
    block, camera_position, float, if_then, inline_fn, min_of, position_world, to_const, to_var,
    vec3, vec3_join,
};
use crate::nodes::{NodeRef, Type};

/// `getGroundProjectedNormal( radiusNode, heightNode )` — where the ray from
/// the camera through this fragment leaves a sphere of `radius` that is cut
/// off by a ground disk `height` below its centre, over the radius.
///
/// It is the `direction` of a [`cube_texture`](crate::nodes::tsl::cube_texture)
/// on a mesh scaled by `radius`. `radius` is that of the projection sphere and
/// should be larger than the scene; `height` is how far off the ground the
/// map's camera was.
pub fn get_ground_projected_normal(
    radius: impl Into<NodeRef>,
    height: impl Into<NodeRef>,
) -> NodeRef {
    let (radius, height) = (radius.into(), height.into());

    // `Fn( ( [ radiusNode, heightNode ] ) => … )`: the nodes themselves are
    // the arguments, so the body closes over them.
    let ground_projected_normal = inline_fn(0, Type::Vec3, move |_| {
        let p = to_const(None, position_world().sub(camera_position()).normalize());
        let cam_pos = to_var(None, camera_position());
        let lowered = cam_pos.y().sub_assign(height.clone());

        // `sphereIntersect()`: the exit distance, or -1 past a miss.
        let b = to_const(None, cam_pos.dot(p.clone()));
        let c = to_const(
            None,
            cam_pos.dot(cam_pos.clone()).sub(radius.mul(radius.clone())),
        );
        let h = to_const(None, b.mul(b.clone()).sub(c.clone()));
        let intersection = h
            .greater_than_equal(0.0)
            .select(h.sqrt().sub(b.clone()), float(-1.0));

        let projected = to_var(None, vec3(0.0, 1.0, 0.0));

        // `diskIntersectWithBackFaceCulling()`, 1e6 for a miss.
        let disk_center = to_const(
            None,
            vec3_join(vec![float(0.0), height.negate(), float(0.0)]),
        );
        let n = to_const(None, vec3(0.0, 1.0, 0.0));
        let d = to_const(None, p.dot(n.clone()));
        let intersection2 = to_var(None, float(1e6));
        let o = to_const(None, cam_pos.sub(disk_center.clone()));
        let t = to_const(None, n.dot(o.clone()).negate().div(d.clone()));
        let q = to_const(None, o.add(p.mul(t.clone())));
        let disk = if_then(
            d.less_than_equal(0.0),
            vec![
                o,
                t.clone(),
                q.clone(),
                if_then(
                    q.dot(q.clone()).less_than(radius.mul(radius.clone())),
                    vec![intersection2.assign(t)],
                ),
            ],
        );

        let hit = if_then(
            intersection.greater_than(0.0),
            vec![
                disk_center,
                n,
                d,
                intersection2.clone(),
                disk,
                projected.assign(
                    cam_pos
                        .add(p.mul(min_of(intersection.clone(), intersection2)))
                        .div(radius.clone()),
                ),
            ],
        );

        block(
            vec![p, cam_pos, lowered, b, c, h, projected.clone(), hit],
            projected,
        )
    });

    crate::nodes::tsl::call(&ground_projected_normal, vec![])
}
