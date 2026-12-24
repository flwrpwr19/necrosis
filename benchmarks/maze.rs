use std::collections::VecDeque;

fn main() {
    let side = 2000usize;
    let mut distance: Vec<i64> = Vec::new();
    for cell in 0..side * side {
        let wall = cell / side % 4 == 2 && cell % side != cell / side * 7919 % (side - 2) + 1;
        let edge = cell < side || cell >= side * (side - 1) || cell % side == 0 || cell % side == side - 1;
        distance.push(if wall || edge { 0 } else { -1 });
    }
    let mut cells = VecDeque::new();
    distance[side + 1] = 1;
    cells.push_back(side + 1);
    let mut visited = 0;
    let mut farthest = 0;
    while let Some(cell) = cells.pop_front() {
        visited += 1;
        let next = distance[cell] + 1;
        farthest = next;
        for near in [cell - 1, cell + 1, cell - side, cell + side] {
            if distance[near] < 0 {
                distance[near] = next;
                cells.push_back(near);
            }
        }
    }
    println!("{}\n{}", visited, farthest);
}
