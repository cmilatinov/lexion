fn main() -> i32 {
    let zero: f32 = 0.0;
    let nan = zero / zero;
    let high: f32 = 3000000000.0;
    let low: f32 = -3000000000.0;
    let max = high as i32;
    let min = low as i32;
    let from_nan = nan as i32;
    let max_ok = if max == 2147483647 { 1 } else { 0 };
    let min_ok = if min == -2147483647 - 1 { 2 } else { 0 };
    let nan_ok = if from_nan == 0 { 4 } else { 0 };
    return max_ok + min_ok + nan_ok;
}
