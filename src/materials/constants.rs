//! Numeric values in three.js r187 constants.js.
use crate::materials::{
    BlendEquation, BlendFactor, Blending, DepthFunc, Side, StencilFunc, StencilOp,
};

// Keep Material.toJSON and MaterialLoader on the same wire values.
macro_rules! constants {
    ($decode:ident, $ty:ident, { $($number:literal => $variant:ident),+ $(,)? }) => {
        pub(crate) fn $decode(value: u32) -> Option<$ty> {
            match value {
                $($number => Some($ty::$variant),)+
                _ => None,
            }
        }

        impl $ty {
            pub(crate) fn json_constant(self) -> u32 {
                match self {
                    $(Self::$variant => $number,)+
                }
            }
        }
    };
}

constants!(blend_equation, BlendEquation, {
    100 => Add,
    101 => Subtract,
    102 => ReverseSubtract,
    103 => Min,
    104 => Max,
});

constants!(blend_factor, BlendFactor, {
    200 => Zero,
    201 => One,
    202 => SrcColor,
    203 => OneMinusSrcColor,
    204 => SrcAlpha,
    205 => OneMinusSrcAlpha,
    206 => DstAlpha,
    207 => OneMinusDstAlpha,
    208 => DstColor,
    209 => OneMinusDstColor,
    210 => SrcAlphaSaturate,
    211 => ConstantColor,
    212 => OneMinusConstantColor,
    213 => ConstantAlpha,
    214 => OneMinusConstantAlpha,
});

constants!(blending, Blending, {
    0 => No,
    1 => Normal,
    2 => Additive,
    3 => Subtractive,
    4 => Multiply,
    5 => Custom,
});

constants!(depth_func, DepthFunc, {
    0 => Never,
    1 => Always,
    2 => Less,
    3 => LessEqual,
    4 => Equal,
    5 => GreaterEqual,
    6 => Greater,
    7 => NotEqual,
});

constants!(side, Side, {
    0 => Front,
    1 => Back,
    2 => Double,
});

constants!(stencil_func, StencilFunc, {
    512 => Never,
    513 => Less,
    514 => Equal,
    515 => LessEqual,
    516 => Greater,
    517 => NotEqual,
    518 => GreaterEqual,
    519 => Always,
});

constants!(stencil_op, StencilOp, {
    0 => Zero,
    7680 => Keep,
    7681 => Replace,
    7682 => Increment,
    7683 => Decrement,
    34055 => IncrementWrap,
    34056 => DecrementWrap,
    5386 => Invert,
});
