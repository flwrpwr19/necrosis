fn total(round: i64) -> usize {
    let mut pieces: Vec<String> = Vec::new();
    for i in 0..8 {
        pieces.push(format!("{}:{}", round, i));
    }
    pieces.iter().map(|piece| piece.len()).sum()
}

fn main() {
    let mut sum = 0;
    for round in 0..500_000 {
        sum += total(round);
    }
    println!("{}", sum);
}
