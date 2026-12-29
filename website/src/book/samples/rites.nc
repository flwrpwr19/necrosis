graft std::io;

rite total(trays: int, each: int) -> int {
    return trays * each;
}

rite report(count: int) {
    if count == 0 {
        io::println("Nothing to report");
        return;
    }
    io::println(count);
}

rite factorial(n: int) -> int {
    if n <= 1 {
        return 1;
    }
    return n * factorial(n - 1);
}

rite main() {
    report(total(4, 12));
    report(0);
    report(factorial(5));
}
