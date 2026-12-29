graft std::io;

tissue Specimen {
    name: str,
    grams: int,
}

impl Specimen {
    rite heavy(&self) -> bool {
        return self.grams > 1000;
    }

    rite trim(&mut self, grams: int) {
        self.grams = self.grams - grams;
    }
}

rite main() {
    vessel mut liver = Specimen { name: "Liver", grams: 1500 };
    io::println(liver.name);
    io::println(liver.heavy());

    liver.trim(600);
    io::println(liver.grams);
    io::println(liver.heavy());
}
