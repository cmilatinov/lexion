use crate::ast::types::{PrimitiveType, Type, TypeCollection};
use generational_arena::Index;

/// A scalar cast between `f32` and a 32-bit integer type that the x86
/// backends lower to SSE conversions.
///
/// Float-to-integer casts truncate toward zero (`cvttss2si`). `u32` casts use
/// the 64-bit conversion forms so values above `i32::MAX` convert correctly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FloatIntegerCast {
    I32ToF32,
    U32ToF32,
    F32ToI32,
    F32ToU32,
}

pub(super) fn float_integer_cast(
    types: &TypeCollection,
    source: Index,
    target: Index,
) -> Option<FloatIntegerCast> {
    match (primitive(types, source)?, primitive(types, target)?) {
        (PrimitiveType::I32, PrimitiveType::F32) => Some(FloatIntegerCast::I32ToF32),
        (PrimitiveType::U32, PrimitiveType::F32) => Some(FloatIntegerCast::U32ToF32),
        (PrimitiveType::F32, PrimitiveType::I32) => Some(FloatIntegerCast::F32ToI32),
        (PrimitiveType::F32, PrimitiveType::U32) => Some(FloatIntegerCast::F32ToU32),
        _ => None,
    }
}

fn primitive(types: &TypeCollection, ty: Index) -> Option<PrimitiveType> {
    match types.get(types.canonicalize(ty))? {
        Type::PrimitiveType(primitive) => Some(*primitive),
        _ => None,
    }
}
