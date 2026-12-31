graft std::collections::Map;
graft std::collections::Vec;
tissue Note {
    title: str,
    lines: Vec[str],
}
tissue State {
    all: Vec[Note],
    marks: Map[str, Vec[int]],
    grid: Vec[Vec[int]],
}
rite add(s: &mut State, title: str) {
    s.all.push(Note { title: title, lines: Vec::new(), });
}
rite row(first: int, second: int) -> Vec[int] {
    vessel mut row: Vec[int] = Vec::new();
    row.push(first);
    row.push(second);
    return row;
}
rite show(marks: Option[&Vec[int]]) {
    match marks {
        Some(found) => io::println(found.len()),
        None => io::println("none"),
    }
}
rite main() {
    vessel mut s = State { all: Vec::new(), marks: Map::new(), grid: Vec::new(), };
    add(&mut s, "first");
    add(&mut s, "second");
    io::println(s.all.len());
    io::println(s.all[1].title);
    s.grid.push(row(1, 2));
    s.grid.push(row(3, 4));
    s.grid[1][0] = 5;
    for row in &s.grid {
        io::println(row[0]);
    }
    s.all[0].lines.push("one");
    s.all[0].lines.push("two");
    io::println(s.all[0].lines.len());
    s.marks.insert("a", row(6, 7));
    show(s.marks.get("a"));
    show(s.marks.get("b"));
    match s.grid.pop() {
        Some(last) => io::println(last[1]),
        None => io::println("none"),
    }
    io::println(s.grid.len());
}
