fn main() -> i32 {
    let big = (-1294967296) as u32;
    let widened = big as f32;
    let narrowed = widened as u32;
    let above = widened > 2147483648.0;
    let exact = narrowed == big;
    let result = if above && exact { 42 } else { 1 };
    return result;
}
