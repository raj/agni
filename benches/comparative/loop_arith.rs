fn calc(a: i64, b: i64) -> i64 {
    (a * 3 + b) % 1000003
}
fn main() {
    let mut acc: i64 = 0;
    for i in 0..100000000i64 {
        acc = (acc + calc(i, i / 7)) % 1000000007;
    }
    println!("loop_arith {}", acc);
}
