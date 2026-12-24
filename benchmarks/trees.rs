struct Tree {
    left: Option<Box<Tree>>,
    right: Option<Box<Tree>>,
}

fn grow(depth: i64) -> Tree {
    if depth == 0 {
        return Tree { left: None, right: None };
    }
    Tree { left: Some(Box::new(grow(depth - 1))), right: Some(Box::new(grow(depth - 1))) }
}

fn count(tree: &Tree) -> i64 {
    tree.left.as_ref().map_or(0, |node| count(node)) + tree.right.as_ref().map_or(0, |node| count(node)) + 1
}

fn main() {
    let mut sum = 0;
    for _ in 0..100 {
        sum += count(&grow(16));
    }
    println!("{}", sum);
}
