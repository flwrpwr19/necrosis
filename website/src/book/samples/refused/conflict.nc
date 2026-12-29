graft std::collections::Vec;
graft std::io;

rite main() {
    vessel mut samples: Vec[int] = Vec::new();
    samples.push(4);
    vessel view = &samples;
    samples.push(9);
    io::println(view.len());
}
