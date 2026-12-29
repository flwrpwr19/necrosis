graft std::io;

rite main() {
    for tray in 0..3 {
        io::println(tray);
    }

    vessel mut left = 10;
    while left > 0 {
        left = left - 4;
    }
    io::println(left);

    for n in 1..100 {
        if n % 2 == 0 {
            continue;
        }
        if n > 7 {
            break;
        }
        io::println(n * n);
    }
}
