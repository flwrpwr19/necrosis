fn main() {
    let n = 20_000_000usize;
    let mut marks: Vec<i64> = Vec::new();
    for _ in 0..n {
        marks.push(1);
    }
    let mut i = 2;
    while i * i < n {
        if marks[i] == 1 {
            let mut j = i * i;
            while j < n {
                marks[j] = 0;
                j += i;
            }
        }
        i += 1;
    }
    let count: i64 = marks[2..].iter().sum();
    println!("{}", count);
}
