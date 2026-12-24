// Floating-point sums over vectors.
graft std::collections::Vec;

rite fill(n: int, seed: float) -> Vec[float] {
    vessel mut cells: Vec[float] = Vec::new();
    vessel mut value = seed;
    for _ in 0..n * n {
        value = value * 1.5 + 0.25;
        if value > 100.0 {
            value = value - 99.5;
        }
        cells.push(value);
    }
    return cells;
}

rite main() {
    vessel n = 500;
    vessel a = fill(n, 0.5);
    vessel b = fill(n, 1.5);
    vessel mut c: Vec[float] = Vec::new();
    for _ in 0..n * n {
        c.push(0.0);
    }
    for i in 0..n {
        for k in 0..n {
            vessel scale = a[i * n + k];
            for j in 0..n {
                c[i * n + j] = c[i * n + j] + scale * b[k * n + j];
            }
        }
    }
    vessel mut above = 0;
    for i in 0..n * n {
        if c[i] > 900000.0 {
            above = above + 1;
        }
    }
    io::println(above);
}
