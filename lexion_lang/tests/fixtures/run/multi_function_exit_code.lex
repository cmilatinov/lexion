fn square(value: i32) -> i32 {
    return value * value;
}

fn sum_of_squares(limit: i32) -> i32 {
    let total: i32 = 0;
    let i: i32 = 1;
    while i <= limit {
        total = total + square(i);
        i = i + 1;
    }
    return total;
}

fn main() -> i32 {
    let first = sum_of_squares(4);
    let second = square(3);
    return first + second + 3;
}
