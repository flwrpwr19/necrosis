graft std::collections::Vec;
graft std::io;

rite filter[T: Copy](items: &[T], predicate: fn(&T) -> bool) -> Vec[T] {
    vessel mut result: Vec[T] = Vec::new();
    for item in items {
        if predicate(item) {
            result.push(*item);
        }
    }
    return result;
}

rite is_even(n: &int) -> bool {
    return *n % 2 == 0;
}

rite main() -> void {
    vessel nums = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    vessel evens = filter(&nums, is_even);
    for n in &evens {
        io::println(n);
    }
}
