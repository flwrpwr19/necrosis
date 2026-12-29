graft std::io;

tissue Point {
    x: int,
    y: int,
}

rite count(n: int) -> str {
    return match n {
        0 => "none",
        1 => "one",
        _ => "many",
    };
}

rite place(point: Point) -> str {
    return match point {
        Point { x: 0, y: 0 } => "at the origin",
        Point { x: 0, y: _ } => "on the left edge",
        _ => "elsewhere",
    };
}

rite main() {
    io::println(count(1));
    io::println(count(40));
    io::println(place(Point { x: 0, y: 0 }));
    io::println(place(Point { x: 0, y: 4 }));

    vessel label = (3, "ribs");
    match label {
        (0, _) => io::println("empty tray"),
        (n, name) => {
            io::println(n);
            io::println(name);
        },
    }
}
