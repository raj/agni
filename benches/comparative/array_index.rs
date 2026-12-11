fn sumof(t: &[i64]) -> i64 {
    let mut s: i64 = 0;
    for &v in t.iter() {
        s += v;
    }
    s
}
fn main() {
    let a: Vec<i64> = (0..65536i64).map(|i| i % 1000).collect();
    let mut total: i64 = 0;
    for _ in 0..2048 {
        total += sumof(&a);
    }
    println!("array_index {}", total % 1000000007);
}
