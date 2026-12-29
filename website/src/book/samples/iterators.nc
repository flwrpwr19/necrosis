graft std::io;
graft std::iter;
graft std::iter::Iterator;

tissue Countdown {
    left: int,
}

impl Iterator for Countdown {
    tissue Item = int;

    rite next(&mut self) -> Option[Item] {
        if self.left == 0 {
            return None;
        }
        self.left = self.left - 1;
        return Some(self.left + 1);
    }
}

rite even(n: &int) -> bool {
    return *n % 2 == 0;
}

rite square(n: int) -> int {
    return n * n;
}

rite main() {
    vessel countdown = Countdown { left: 3 };
    for n in countdown {
        io::println(n);
    }

    vessel kept = iter::filter(Countdown { left: 6 }, even);
    for n in &kept {
        io::println(*n);
    }

    vessel squares = iter::map(Countdown { left: 3 }, square);
    io::println(squares[0]);
}
