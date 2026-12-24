// Small records in options, made by one rite and used by another.
tissue Point {
    x: int,
    y: int,
}

rite make(i: int) -> Option[Point] {
    if i % 3 == 0 {
        return None;
    }
    return Some(Point { x: i, y: i + 1 });
}

rite main() {
    vessel mut sum = 0;
    for i in 0..50000000 {
        match make(i) {
            Some(point) => {
                sum = (sum + point.x * point.y) % 1000003;
            },
            None => {},
        }
    }
    io::println(sum);
}
