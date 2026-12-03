fn main() -> i32 {
    let whole: i32 = 3;
    let value = whole as f32 + 4.9;
    let truncated = value as i32;
    let literal = 2.75 as i32;
    return truncated + literal;
}
