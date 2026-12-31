// An enum, a result and a tuple that hold lists and maps, and arrays in a tuple and a list.
graft std::collections::Map;
graft std::collections::Vec;
tissue Page {
    grid: Vec[[int; 2]],
    shapes: Vec[Shape],
}
tissue Shape {
    Path(Vec[int]),
    Names(Map[str, Vec[int]], int),
    Empty,
}
rite list(first: int, count: int) -> Vec[int] {
    vessel mut made: Vec[int] = Vec::new();
    for i in 0..count {
        made.push(first + i);
    }
    return made;
}
rite names(first: int) -> Shape {
    vessel mut made: Map[str, Vec[int]] = Map::new();
    made.insert("a", list(first, 3));
    return Shape::Names(made, first);
}
rite size(shape: Shape) -> int {
    return match shape {
        Shape::Path(steps) => steps.len(),
        Shape::Names(found, more) => found.len() + more,
        Shape::Empty => 0,
    };
}
rite steps(shape: Shape) -> Vec[int] {
    return match shape {
        Shape::Path(steps) => steps,
        Shape::Names(_, more) => list(more, 1),
        Shape::Empty => Vec::new(),
    };
}
// Prints the size of each shape, from the last one to the first.
rite empty(all: &mut Vec[Shape]) {
    while all.len() > 0 {
        match all.pop() {
            Some(shape) => io::println(size(shape)),
            None => io::println("none"),
        }
    }
}
rite read(count: int) -> Result[Vec[int], str] {
    if count < 0 {
        return Err("no list");
    }
    return Ok(list(10, count));
}
// The list from the first call is still there when the second one fails.
rite both(first: int, second: int) -> Result[Vec[int], str] {
    vessel mut found = read(first)?;
    vessel more = read(second)?;
    found.push(more.len());
    return Ok(found);
}
rite show(found: Result[Vec[int], str]) {
    match found {
        Ok(rows) => io::println(rows[rows.len() - 1]),
        Err(why) => io::println(why),
    }
}
rite results() {
    show(both(2, 3));
    show(both(2, -1));
    show(both(-1, 2));
    // Nobody looks at these.
    both(1, 1);
    both(1, -1);
    vessel _unused = read(4);
}
rite shapes() {
    vessel mut all: Vec[Shape] = Vec::new();
    all.push(Shape::Path(list(1, 4)));
    all.push(names(20));
    all.push(Shape::Empty);
    all.push(Shape::Path(list(5, 2)));
    all.push(names(30));
    all[0] = Shape::Path(list(7, 1));
    match all.pop() {
        Some(shape) => {
            vessel made = steps(shape);
            io::println(made[0]);
        },
        None => io::println("none"),
    }
    match all.pop() {
        Some(shape) => {
            vessel mut taken = steps(shape);
            taken.push(9);
            io::println(taken[2]);
        },
        None => io::println("none"),
    }
    all.pop();
    empty(&mut all);
    all.push(names(1));
    all.push(Shape::Path(list(1, 1)));
    vessel _unused = names(40);
}
rite pairs() {
    vessel pair = ([1, 2], list(3, 2));
    vessel (numbers, rows) = pair;
    // The tuple still has its handle to the same list.
    vessel mut longer = rows;
    longer.push(numbers[1]);
    io::println(longer[2]);
    vessel mut kept: Vec[([int; 2], Vec[int])] = Vec::new();
    kept.push(([4, 5], longer));
    kept.push(([6, 7], list(8, 2)));
    kept.push(([1, 1], list(1, 1)));
    kept.pop();
    kept[0] = ([2, 3], list(5, 5));
    match kept.pop() {
        Some((few, more)) => {
            vessel mut taken = more;
            taken.push(few[0]);
            io::println(taken[1] + taken[2]);
        },
        None => io::println("none"),
    }
    io::println(kept.len());
    vessel _unused = ([1, 2], list(1, 1));
}
rite arrays() {
    vessel mut grid: Vec[[int; 2]] = Vec::new();
    grid.push([1, 2]);
    grid.push([3, 4]);
    grid.push([5, 6]);
    grid[0] = [7, 8];
    io::println(grid[0][1]);
    for row in &grid {
        io::println(row[0]);
    }
    match grid.pop() {
        Some(row) => io::println(row[1]),
        None => io::println("none"),
    }
    grid.pop();
    io::println(grid.len());
}
rite change(page: &mut Page) {
    // Each of these works on another handle to a list that the record keeps.
    page.grid.push([1, 2]);
    page.grid[0] = [3, 4];
    page.shapes.push(names(5));
    page.shapes[0] = Shape::Path(list(6, 2));
    page.shapes.push(Shape::Path(list(1, 5)));
}
rite pages() {
    vessel mut page = Page { grid: Vec::new(), shapes: Vec::new(), };
    change(&mut page);
    change(&mut page);
    io::println(page.grid.len());
    io::println(page.grid[0][1] + page.grid[1][1]);
    match page.shapes.pop() {
        Some(shape) => io::println(size(shape)),
        None => io::println("none"),
    }
    io::println(page.shapes.len());
}
rite main() {
    results();
    shapes();
    pairs();
    arrays();
    pages();
}
