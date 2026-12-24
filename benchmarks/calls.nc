// Calls of small rites.
rite fib(n: int) -> int {
    if n < 2 {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

rite main() {
    io::println(fib(42));
}
