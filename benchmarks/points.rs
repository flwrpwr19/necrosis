struct Point {
    x: i64,
    y: i64,
}

fn make(i: i64) -> Option<Point> {
    if i % 3 == 0 {
        return None;
    }
    Some(Point { x: i, y: i + 1 })
}

fn main() {
    let mut sum = 0;
    for i in 0..50_000_000 {
        if let Some(point) = make(i) {
            sum = (sum + point.x * point.y) % 1000003;
        }
    }
    println!("{}", sum);
}
