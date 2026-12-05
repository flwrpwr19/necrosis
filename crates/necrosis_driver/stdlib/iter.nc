graft std::collections::Vec;

expose graft Iterator {
    tissue Item;
    rite next(&mut self) -> Option[Item];
}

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
