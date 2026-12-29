graft std::collections::Vec;
graft std::io;

rite total(samples: &Vec[int]) -> int {
    vessel mut sum = 0;
    for sample in samples {
        sum = sum + *sample;
    }
    return sum;
}

rite record(samples: &mut Vec[int], count: int) {
    samples.push(count);
}

rite main() {
    vessel mut samples: Vec[int] = Vec::new();
    record(&mut samples, 4);
    record(&mut samples, 9);
    io::println(total(&samples));
    io::println(samples.len());
}
