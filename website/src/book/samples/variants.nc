graft std::io;

tissue Size {
    width: float,
    height: float,
}

tissue Slide {
    Round(float),
    Square(Size),
    Blank,
}

rite area(slide: Slide) -> float {
    return match slide {
        Slide::Round(radius) => 3.14 * radius * radius,
        Slide::Square(size) => size.width * size.height,
        Slide::Blank => 0.0,
    };
}

rite main() {
    io::println(area(Slide::Round(2.0)));
    io::println(area(Slide::Square(Size { width: 3.0, height: 1.5 })));
    io::println(area(Slide::Blank));
}
