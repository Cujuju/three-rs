//! Numeric values in three.js r187 constants.js.
use crate::materials::{
    BlendEquation, BlendFactor, Blending, Combine, DepthFunc, NormalMapType, Side, StencilFunc,
    StencilOp,
};

pub(super) fn blend_equation(value: u32) -> Option<BlendEquation> {
    Some(match value {
        100 => BlendEquation::Add,
        101 => BlendEquation::Subtract,
        102 => BlendEquation::ReverseSubtract,
        103 => BlendEquation::Min,
        104 => BlendEquation::Max,
        _ => return None,
    })
}

pub(super) fn blend_factor(value: u32) -> Option<BlendFactor> {
    Some(match value {
        200 => BlendFactor::Zero,
        201 => BlendFactor::One,
        202 => BlendFactor::SrcColor,
        203 => BlendFactor::OneMinusSrcColor,
        204 => BlendFactor::SrcAlpha,
        205 => BlendFactor::OneMinusSrcAlpha,
        206 => BlendFactor::DstAlpha,
        207 => BlendFactor::OneMinusDstAlpha,
        208 => BlendFactor::DstColor,
        209 => BlendFactor::OneMinusDstColor,
        210 => BlendFactor::SrcAlphaSaturate,
        211 => BlendFactor::ConstantColor,
        212 => BlendFactor::OneMinusConstantColor,
        213 => BlendFactor::ConstantAlpha,
        214 => BlendFactor::OneMinusConstantAlpha,
        _ => return None,
    })
}

pub(super) fn blending(value: u32) -> Option<Blending> {
    Some(match value {
        0 => Blending::No,
        1 => Blending::Normal,
        2 => Blending::Additive,
        3 => Blending::Subtractive,
        4 => Blending::Multiply,
        5 => Blending::Custom,
        _ => return None,
    })
}

pub(super) fn combine(value: u32) -> Option<Combine> {
    Some(match value {
        0 => Combine::Multiply,
        1 => Combine::Mix,
        2 => Combine::Add,
        _ => return None,
    })
}

pub(super) fn depth_func(value: u32) -> Option<DepthFunc> {
    Some(match value {
        0 => DepthFunc::Never,
        1 => DepthFunc::Always,
        2 => DepthFunc::Less,
        3 => DepthFunc::LessEqual,
        4 => DepthFunc::Equal,
        5 => DepthFunc::GreaterEqual,
        6 => DepthFunc::Greater,
        7 => DepthFunc::NotEqual,
        _ => return None,
    })
}

pub(super) fn normal_map_type(value: u32) -> Option<NormalMapType> {
    Some(match value {
        0 => NormalMapType::TangentSpace,
        1 => NormalMapType::ObjectSpace,
        _ => return None,
    })
}

pub(super) fn side(value: u32) -> Option<Side> {
    Some(match value {
        0 => Side::Front,
        1 => Side::Back,
        2 => Side::Double,
        _ => return None,
    })
}

pub(super) fn stencil_func(value: u32) -> Option<StencilFunc> {
    Some(match value {
        512 => StencilFunc::Never,
        513 => StencilFunc::Less,
        514 => StencilFunc::Equal,
        515 => StencilFunc::LessEqual,
        516 => StencilFunc::Greater,
        517 => StencilFunc::NotEqual,
        518 => StencilFunc::GreaterEqual,
        519 => StencilFunc::Always,
        _ => return None,
    })
}

pub(super) fn stencil_op(value: u32) -> Option<StencilOp> {
    Some(match value {
        0 => StencilOp::Zero,
        7680 => StencilOp::Keep,
        7681 => StencilOp::Replace,
        7682 => StencilOp::Increment,
        7683 => StencilOp::Decrement,
        34055 => StencilOp::IncrementWrap,
        34056 => StencilOp::DecrementWrap,
        5386 => StencilOp::Invert,
        _ => return None,
    })
}
