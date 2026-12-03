fn main() -> i32 {
    let signed: i32 = -3;
    let unsigned = (-1294967296) as u32;
    let from_signed = signed as f32;
    let from_unsigned = unsigned as f32;
    let to_signed = from_signed as i32;
    let to_unsigned = from_unsigned as u32;
    let literal = 2.75 as i32;
    let exact = to_unsigned == unsigned;
    let result = if exact { to_signed + literal + 10 } else { 0 };
    return result;
}
