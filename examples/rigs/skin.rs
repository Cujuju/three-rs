use std::rc::Rc;
use three_rs::core::BufferAttribute;
use three_rs::nodes::{node::Type, tsl::*, NodeRef};
use three_rs::textures::DataArrayTexture;
use three_rs::ObjectRef;

pub const MATRIX_COLUMNS: u32 = 4;

fn bone(palette: &DataArrayTexture, joint: NodeRef, layer: &NodeRef) -> NodeRef {
    let first = joint.to_int().mul(int(MATRIX_COLUMNS.into()));
    mat4_join(
        (0..MATRIX_COLUMNS)
            .map(|i| {
                texture_load_array(
                    palette,
                    ivec2(first.add(int(i.into())), int(0)),
                    layer.clone(),
                )
            })
            .collect(),
    )
}

pub fn skin(mesh: &ObjectRef, palette: &DataArrayTexture, slots: &Rc<BufferAttribute>) -> NodeRef {
    let layer = buffer_attribute(slots).to_int();
    let joints = attribute("skinIndex", Type::UVec4);
    let weights = attribute("skinWeight", Type::Vec4);
    let pose = bone(palette, joints.x(), &layer)
        .mul(weights.x())
        .add(bone(palette, joints.y(), &layer).mul(weights.y()))
        .add(bone(palette, joints.z(), &layer).mul(weights.z()))
        .add(bone(palette, joints.w(), &layer).mul(weights.w()))
        .to_var("skinPose");
    let transform = |name, w| {
        pose.mul(vec4_join(vec![attribute(name, Type::Vec3), float(w)]))
            .xyz()
    };
    // r187 runs positionNode after instancing. Start from raw vertices and place the posed position and normal together.
    block(
        vec![
            position_local().assign(transform("position", 1.0)),
            normal_local().assign(transform("normal", 0.0)),
            instanced_mesh(mesh),
        ],
        position_local(),
    )
}
