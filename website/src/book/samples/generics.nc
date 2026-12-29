graft std::io;

tissue Pair[T] {
    left: T,
    right: T,
}

rite swap[T: Copy](pair: Pair[T]) -> Pair[T] {
    return Pair { left: pair.right, right: pair.left };
}

rite above[T: Ord](value: T, limit: T) -> bool {
    return value > limit;
}

rite main() {
    vessel numbers = swap(Pair { left: 1, right: 2 });
    io::println(numbers.left);

    vessel names = swap(Pair { left: "rib", right: "jaw" });
    io::println(names.left);

    io::println(above(37.8, 37.0));
    io::println(above(3, 9));
}
