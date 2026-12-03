fn widen(value: char) -> u32 {
    return value as u32;
}

fn main(value: char) -> i32 {
    let same = value as char;
    let unsigned = widen(same);
    return value as i32;
}
