use std::rc::Rc;
use three_rs::materials::{BlendFactor, Blending, PointsNodeMaterial};
use three_rs::nodes::{tsl::*, Type};
use three_rs::objects::Payload;
use three_rs::{ObjectRef, Sprite};

pub const FIRST: [f32; 3] = [-1.0, 2.0, 3.0];
pub const COUNT: usize = 32;

pub(super) fn fireflies() -> ObjectRef {
    let mut positions = Vec::from(FIRST);
    for i in 1..COUNT {
        let angle = std::f32::consts::TAU * i as f32 / COUNT as f32;
        positions.extend([4.0 * angle.cos(), 2.8 + 0.8 * (angle * 5.0).sin(), 3.0]);
    }
    let mut material = PointsNodeMaterial::points();
    material.position_node = Some(instanced_data_attribute(
        &Rc::new(positions),
        3,
        0,
        Type::Vec3,
    ));
    material.size_node = Some(float(12.0).add(instance_index().to(Type::F32).sin().mul(4.0)));
    material.size_attenuation = false;
    let glow = float(1.0).sub(smoothstep(0.0, 0.5, uv().sub(0.5).length()));
    material.fragment_node = Some(vec4(0.7, 0.4, 0.05, 0.0).mul(glow));
    material.transparent = true;
    material.depth_write = false;
    material.blending = Blending::Custom;
    material.blend_src = BlendFactor::One;
    material.blend_dst = BlendFactor::One;
    let swarm = Sprite::new(material);
    {
        let mut object = swarm.borrow_mut();
        if let Payload::Sprite(sprite) = &mut object.payload {
            sprite.count = COUNT;
        }
        object.frustum_culled = false;
        object.render_order = 1.0;
    }
    swarm
}
