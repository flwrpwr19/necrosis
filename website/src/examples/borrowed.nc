tissue Sample {
    label: str,
}

rite archive(sample: &Sample) {
    io::println("Archived " ++ sample.label);
}

rite main() {
    vessel sample = Sample { label: "N-07" };
    archive(&sample);
    io::println(sample.label);
}
