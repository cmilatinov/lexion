use lexion_lang::ast::types::PrimitiveType;
use lexion_lang::casts::{classify_scalar, ScalarRepr};

const SCALARS: [(&str, PrimitiveType); 5] = [
    ("i32", PrimitiveType::I32),
    ("u32", PrimitiveType::U32),
    ("f32", PrimitiveType::F32),
    ("bool", PrimitiveType::BOOL),
    ("char", PrimitiveType::CHAR),
];

/// Prints the cast table over every pair of scalar primitives, one row per
/// source type, so the table can be reviewed as a document.
#[test]
fn scalar_cast_table() {
    let mut lines = Vec::new();
    for (from_name, from) in SCALARS {
        for (to_name, to) in SCALARS {
            let from_repr = ScalarRepr::of(from).expect("scalar primitive");
            let to_repr = ScalarRepr::of(to).expect("scalar primitive");
            let class = classify_scalar(from_repr, to_repr)
                .map(|class| class.to_string())
                .unwrap_or_else(|_| String::from("unsupported"));
            lines.push(format!("{from_name:>4} as {to_name:<4} => {class}"));
        }
    }
    insta::assert_snapshot!(lines.join("\n"));
}

#[test]
fn str_has_no_scalar_representation() {
    assert_eq!(ScalarRepr::of(PrimitiveType::STR), None);
}
