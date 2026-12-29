graft std::fmt;
graft std::io;

graft Weighed {
    rite name(&self) -> str;
    rite grams(&self) -> int;
}

tissue Bone {
    label: str,
    grams: int,
}

tissue Jar {
    organ: str,
    fluid: int,
}

impl Weighed for Bone {
    rite name(&self) -> str {
        return self.label;
    }

    rite grams(&self) -> int {
        return self.grams;
    }
}

impl Weighed for Jar {
    rite name(&self) -> str {
        return "Jar of " ++ self.organ;
    }

    rite grams(&self) -> int {
        return self.fluid + 400;
    }
}

rite describe[T: Weighed](item: &T) {
    io::println(fmt::format("{}: {} g", item.name(), item.grams()));
}

rite main() {
    vessel rib = Bone { label: "Rib", grams: 30 };
    vessel jar = Jar { organ: "liver", fluid: 900 };
    describe(&rib);
    describe(&jar);
}
