// The shortest way through a maze: a queue of cells to visit and a vector of distances.
graft std::collections::Queue;
graft std::collections::Vec;

rite main() {
    vessel side = 2000;
    vessel mut distance: Vec[int] = Vec::new();
    for cell in 0..side * side {
        vessel wall = cell / side % 4 == 2 && cell % side != cell / side * 7919 % (side - 2) + 1;
        vessel edge = cell < side || cell >= side * (side - 1) || cell % side == 0 || cell % side == side - 1;
        if wall || edge {
            distance.push(0);
        } else {
            distance.push(-1);
        }
    }
    vessel mut cells: Queue[int] = Queue::new();
    distance[side + 1] = 1;
    cells.push(side + 1);
    vessel mut visited = 0;
    vessel mut farthest = 0;
    while cells.len() > 0 {
        match cells.pop() {
            Some(cell) => {
                visited = visited + 1;
                vessel next = distance[cell] + 1;
                farthest = next;
                if distance[cell - 1] < 0 {
                    distance[cell - 1] = next;
                    cells.push(cell - 1);
                }
                if distance[cell + 1] < 0 {
                    distance[cell + 1] = next;
                    cells.push(cell + 1);
                }
                if distance[cell - side] < 0 {
                    distance[cell - side] = next;
                    cells.push(cell - side);
                }
                if distance[cell + side] < 0 {
                    distance[cell + side] = next;
                    cells.push(cell + side);
                }
            },
            None => {},
        }
    }
    io::println(visited);
    io::println(farthest);
}
