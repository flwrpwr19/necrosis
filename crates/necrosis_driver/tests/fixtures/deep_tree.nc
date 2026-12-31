graft std::collections::Vec;
tissue Tree {
    inner: Vec[Tree],
}
rite grow(depth: int) -> Tree {
    vessel mut tree = Tree { inner: Vec::new(), };
    for _ in 0..depth {
        vessel mut inner: Vec[Tree] = Vec::new();
        inner.push(tree);
        tree = Tree { inner: inner, };
    }
    return tree;
}
rite main() {
    vessel tree = grow(100000);
    if tree.inner.len() == 1 {
        io::println("done");
    }
}
