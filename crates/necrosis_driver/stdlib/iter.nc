graft std::collections::Vec;

/// A cursor that yields Some(item) on each step and None at the end.
expose graft Iterator {
    tissue Item;
    rite next(&mut self) -> Option[Item];
}

/// Consume the iterator and collect the transformed items in order.
expose rite map[I: Iterator, T](source: I, transform: fn(I::Item) -> T) -> Vec[T] {
    vessel mut cursor = source;
    vessel mut output: Vec[T] = Vec::new();
    while true {
        match cursor.next() {
            Some(item) => output.push(transform(item)),
            None => { break; },
        }
    }
    return output;
}

/// Consume the iterator and collect items for which the borrowed predicate returns true.
expose rite filter[I: Iterator](source: I, keep: fn(&I::Item) -> bool) -> Vec[I::Item] {
    vessel mut cursor = source;
    vessel mut output: Vec[I::Item] = Vec::new();
    while true {
        match cursor.next() {
            Some(item) => {
                if keep(&item) { output.push(item); }
            },
            None => { break; },
        }
    }
    return output;
}
