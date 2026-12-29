graft std::io;

tissue Specimen {
    name: str,
    grams: int,
}

rite heavier(a: &'a Specimen, b: &'a Specimen) -> &'a Specimen {
    if a.grams > b.grams {
        return a;
    }
    return b;
}

rite main() {
    vessel heart = Specimen { name: "Heart", grams: 310 };
    vessel liver = Specimen { name: "Liver", grams: 1500 };
    vessel winner = heavier(&heart, &liver);
    io::println(winner.name);
}
