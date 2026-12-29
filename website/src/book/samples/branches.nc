graft std::io;

rite grade(score: int) -> str {
    if score >= 90 {
        return "intact";
    } else if score >= 50 {
        return "worn";
    }
    return "decayed";
}

rite main() {
    io::println(grade(95));
    io::println(grade(50));
    io::println(grade(7));

    vessel shelf = if grade(95) == "intact" {
        1
    } else {
        2
    };
    io::println(shelf);
}
