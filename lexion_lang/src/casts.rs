//! The cast table: which `as` casts are legal and how each one converts.
//!
//! The type checker accepts a cast exactly when [`classify`] returns a
//! [`CastClass`], and every backend lowers a cast from its class, so the
//! language and the backends cannot disagree about which casts exist.

use crate::ast::types::{PrimitiveType, Type, TypeCollection};
use generational_arena::Index;
use std::fmt::{Display, Formatter};

/// An integer representation: its width in bits and whether it is signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntRepr {
    pub bits: u8,
    pub signed: bool,
}

/// An IEEE-754 binary floating-point representation of `bits` width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloatRepr {
    pub bits: u8,
}

/// How a scalar primitive is represented for casting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarRepr {
    Int(IntRepr),
    Float(FloatRepr),
    Bool,
    Char,
}

/// `bool` and `char` are one-byte unsigned values (see the primitive layouts),
/// so casting either to an integer zero-extends this representation.
const BYTE: IntRepr = IntRepr {
    bits: 8,
    signed: false,
};

impl ScalarRepr {
    pub fn of(primitive: PrimitiveType) -> Option<Self> {
        match primitive {
            PrimitiveType::I32 => Some(Self::Int(IntRepr {
                bits: 32,
                signed: true,
            })),
            PrimitiveType::U32 => Some(Self::Int(IntRepr {
                bits: 32,
                signed: false,
            })),
            PrimitiveType::F32 => Some(Self::Float(FloatRepr { bits: 32 })),
            PrimitiveType::BOOL => Some(Self::Bool),
            PrimitiveType::CHAR => Some(Self::Char),
            PrimitiveType::STR => None,
        }
    }
}

/// What happens to a float value outside the target integer's range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overflow {
    /// Keep the low bits of the wider conversion result.
    Wrap,
    /// Clamp to the target's `MIN`/`MAX`; NaN becomes zero (Rust `as`).
    Saturate,
}

/// How a legal cast converts its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastClass {
    /// Same bits, new type: `T -> T`, same-width integers, and `&T -> &U`.
    Reinterpret,
    /// Widen an integer; `from.signed` picks sign- or zero-extension.
    Extend {
        from: IntRepr,
        to: IntRepr,
    },
    /// Narrow an integer, keeping its low `to.bits` bits.
    Truncate {
        to: IntRepr,
    },
    /// Compare against zero: any non-zero value becomes `true`.
    ToBool {
        from: ScalarRepr,
    },
    IntToFloat {
        from: IntRepr,
        to: FloatRepr,
    },
    /// Truncate toward zero, handling out-of-range values per `overflow`.
    FloatToInt {
        from: FloatRepr,
        to: IntRepr,
        overflow: Overflow,
    },
    FloatToFloat {
        from: FloatRepr,
        to: FloatRepr,
    },
}

/// The cast is not part of the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastError;

/// Classifies a cast between two types, or rejects it.
pub fn classify(types: &TypeCollection, from: Index, to: Index) -> Result<CastClass, CastError> {
    if types.eq(from, to) {
        return Ok(CastClass::Reinterpret);
    }
    match (
        types.get(types.canonicalize(from)),
        types.get(types.canonicalize(to)),
    ) {
        (Some(Type::RefType(_)), Some(Type::RefType(_))) => Ok(CastClass::Reinterpret),
        (Some(Type::PrimitiveType(from)), Some(Type::PrimitiveType(to))) => classify_scalar(
            ScalarRepr::of(*from).ok_or(CastError)?,
            ScalarRepr::of(*to).ok_or(CastError)?,
        ),
        _ => Err(CastError),
    }
}

/// Classifies a cast between two scalar representations.
pub fn classify_scalar(from: ScalarRepr, to: ScalarRepr) -> Result<CastClass, CastError> {
    use ScalarRepr::{Bool, Char, Float, Int};
    match (from, to) {
        (from, to) if from == to => Ok(CastClass::Reinterpret),
        (Int(from), Int(to)) => Ok(int_to_int(from, to)),
        (Bool | Char, Int(to)) => Ok(int_to_int(BYTE, to)),
        (Int(_), Bool) => Ok(CastClass::ToBool { from }),
        (Int(from), Float(to)) => Ok(CastClass::IntToFloat { from, to }),
        (Float(from), Int(to)) => Ok(CastClass::FloatToInt {
            from,
            to,
            overflow: Overflow::Saturate,
        }),
        (Float(from), Float(to)) => Ok(CastClass::FloatToFloat { from, to }),
        // No casts into `char`, and none between `bool`/`char` and floats or
        // each other.
        _ => Err(CastError),
    }
}

fn int_to_int(from: IntRepr, to: IntRepr) -> CastClass {
    match from.bits.cmp(&to.bits) {
        std::cmp::Ordering::Equal => CastClass::Reinterpret,
        std::cmp::Ordering::Less => CastClass::Extend { from, to },
        std::cmp::Ordering::Greater => CastClass::Truncate { to },
    }
}

impl Display for IntRepr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", if self.signed { 'i' } else { 'u' }, self.bits)
    }
}

impl Display for FloatRepr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "f{}", self.bits)
    }
}

impl Display for ScalarRepr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ScalarRepr::Int(repr) => write!(f, "{repr}"),
            ScalarRepr::Float(repr) => write!(f, "{repr}"),
            ScalarRepr::Bool => write!(f, "bool"),
            ScalarRepr::Char => write!(f, "char"),
        }
    }
}

impl Display for CastClass {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            CastClass::Reinterpret => write!(f, "reinterpret"),
            CastClass::Extend { from, to } => write!(f, "extend {from}->{to}"),
            CastClass::Truncate { to } => write!(f, "truncate ->{to}"),
            CastClass::ToBool { from } => write!(f, "to-bool {from}"),
            CastClass::IntToFloat { from, to } => write!(f, "int-to-float {from}->{to}"),
            CastClass::FloatToInt { from, to, overflow } => {
                let overflow = match overflow {
                    Overflow::Wrap => "wrap",
                    Overflow::Saturate => "saturate",
                };
                write!(f, "float-to-int {from}->{to} {overflow}")
            }
            CastClass::FloatToFloat { from, to } => write!(f, "float-to-float {from}->{to}"),
        }
    }
}
