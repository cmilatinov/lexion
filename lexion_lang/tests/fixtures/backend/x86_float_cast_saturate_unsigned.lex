fn main() -> i32 {
    let zero: f32 = 0.0;
    let nan = zero / zero;
    let negative: f32 = -1.0;
    let huge: f32 = 10000000000.0;
    let max = ~0 as u32;
    let from_negative = negative as u32;
    let from_huge = huge as u32;
    let from_nan = nan as u32;
    let negative_ok = if from_negative == (0 as u32) { 1 } else { 0 };
    let huge_ok = if from_huge == max { 2 } else { 0 };
    let nan_ok = if from_nan == (0 as u32) { 4 } else { 0 };
    return negative_ok + huge_ok + nan_ok;
}
