fn main() -> i32 {
    let value: f32 = -7.9;
    let count: i32 = -5;
    let scaled = count as f32 * 2.5;
    let truncated = value as i32;
    let scaled_truncated = scaled as i32;
    return truncated + scaled_truncated + 30;
}
