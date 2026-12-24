use std::collections::HashMap;

fn main() {
    let mut counts: HashMap<i64, i64> = HashMap::new();
    for i in 0..10_000_000i64 {
        let key = i * 7919 % 100003;
        let old = counts.get(&key).copied().unwrap_or(0);
        counts.insert(key, old + 1);
    }
    let mut sum = 0;
    for key in 0..200_000 {
        if let Some(value) = counts.get(&key) {
            sum = (sum * 31 + value) % 1000003;
        }
    }
    println!("{}\n{}", counts.len(), sum);
}
