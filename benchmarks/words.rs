use std::collections::HashMap;

fn main() {
    let mut text = String::new();
    for i in 0..2000 {
        text.push_str(&format!("word{} ", i * 7919 % 1009));
    }
    let mut counts: HashMap<String, i64> = HashMap::new();
    for _ in 0..500 {
        let words: Vec<&str> = text.split(' ').collect();
        for word in &words[..words.len() - 1] {
            // The map keeps its own copy of a new key.
            match counts.get_mut(*word) {
                Some(count) => *count += 1,
                None => {
                    counts.insert(word.to_string(), 1);
                }
            }
        }
    }
    let mut sum = 0;
    for i in 0..1009 {
        if let Some(count) = counts.get(&format!("word{}", i)) {
            sum = (sum * 31 + count) % 1000003;
        }
    }
    println!("{}\n{}", counts.len(), sum);
}
