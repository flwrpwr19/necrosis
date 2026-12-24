// Trees of small records in options: made, counted and let go.
tissue Tree {
    left: Option[Tree],
    right: Option[Tree],
}

rite grow(depth: int) -> Tree {
    if depth == 0 {
        return Tree { left: None, right: None };
    }
    return Tree { left: Some(grow(depth - 1)), right: Some(grow(depth - 1)) };
}

rite count(tree: Tree) -> int {
    vessel left = match tree.left {
        Some(node) => count(node),
        None => 0,
    };
    vessel right = match tree.right {
        Some(node) => count(node),
        None => 0,
    };
    return left + right + 1;
}

rite main() {
    vessel mut sum = 0;
    for _ in 0..100 {
        sum = sum + count(grow(16));
    }
    io::println(sum);
}
