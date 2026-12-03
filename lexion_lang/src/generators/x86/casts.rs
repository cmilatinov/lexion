//! Which cast classes the x86 backends lower, and the diagnostic for the rest.
//!
//! Legality comes from [`crate::casts::classify`]; this only narrows it to the
//! widths the backends store today (32-bit integers and `f32`).

use crate::ast::types::{Type, TypeCollection};
use crate::casts::{self, CastClass, IntRepr, ScalarRepr};
use generational_arena::Index;

/// Classifies a cast and returns it when the x86 backends can lower it.
pub(super) fn lowered_cast(types: &TypeCollection, from: Index, to: Index) -> Option<CastClass> {
    let class = casts::classify(types, from, to).ok()?;
    let supported = match class {
        // Reference reinterprets would need pointer-width moves.
        CastClass::Reinterpret => is_primitive(types, from) && is_primitive(types, to),
        CastClass::Extend { from, to } => from.bits == 8 && to.bits == 32,
        CastClass::Truncate { to } => matches!(to.bits, 8 | 32),
        CastClass::ToBool { from } => matches!(from, ScalarRepr::Int(IntRepr { bits: 32, .. })),
        // A 64-bit source or `f64` target would need other instruction forms
        // (`cvtsi2sd`, and an unsigned 64-bit fix-up).
        CastClass::IntToFloat { from, to } => from.bits == 32 && to.bits == 32,
        CastClass::FloatToInt { from, to, .. } => from.bits == 32 && to.bits == 32,
        CastClass::FloatToFloat { .. } => false,
    };
    supported.then_some(class)
}

/// The diagnostic for a cast the backend named `backend` cannot lower.
pub(super) fn unsupported_cast_message(
    backend: &str,
    types: &TypeCollection,
    from: Option<Index>,
    to: Option<Index>,
) -> Option<String> {
    let Some(from) = from else {
        return Some(format!(
            "{backend} does not support casts from unknown values yet"
        ));
    };
    let Some(to) = to else {
        return Some(format!(
            "{backend} does not support casts to unknown values yet"
        ));
    };
    lowered_cast(types, from, to).is_none().then(|| {
        format!(
            "{backend} does not support casts from `{}` to `{}` yet",
            types.to_string_index(from),
            types.to_string_index(to)
        )
    })
}

fn is_primitive(types: &TypeCollection, ty: Index) -> bool {
    matches!(
        types.get(types.canonicalize(ty)),
        Some(Type::PrimitiveType(_))
    )
}
