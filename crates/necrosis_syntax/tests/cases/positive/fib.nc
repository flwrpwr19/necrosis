rite fib(n: int) -> int {
    if n <= 1 { return n; }
    return fib(n - 1) + fib(n - 2);
}

rite main() -> void {
    for i in 0..10 {
        io::println(fib(i));
    }
}
