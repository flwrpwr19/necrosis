graft std::fmt;
graft std::io;

rite main() {
    vessel bone = "Femur";
    vessel samples = 15;

    io::println("Bone: " ++ bone);
    io::println(fmt::format("{} has {} samples", bone, samples));
    io::println(samples / 2);
    io::println(samples % 2);
}
