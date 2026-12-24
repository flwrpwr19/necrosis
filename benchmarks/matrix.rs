fn fill(n: usize, seed: f64) -> Vec<f64> {
    let mut cells = Vec::new();
    let mut value = seed;
    for _ in 0..n * n {
        value = value * 1.5 + 0.25;
        if value > 100.0 {
            value -= 99.5;
        }
        cells.push(value);
    }
    cells
}

fn main() {
    let n = 500;
    let a = fill(n, 0.5);
    let b = fill(n, 1.5);
    let mut c = vec![0.0; n * n];
    for i in 0..n {
        for k in 0..n {
            let scale = a[i * n + k];
            for j in 0..n {
                c[i * n + j] += scale * b[k * n + j];
            }
        }
    }
    let above = c.iter().filter(|cell| **cell > 900000.0).count();
    println!("{}", above);
}
