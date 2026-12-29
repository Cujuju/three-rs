//! Subclass constants from three.js r187 constants.js.
pub(super) use crate::materials::constants::*;
use crate::materials::{Combine, NormalMapType};

pub(super) fn combine(value: u32) -> Option<Combine> {
    Some(match value {
        0 => Combine::Multiply,
        1 => Combine::Mix,
        2 => Combine::Add,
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
