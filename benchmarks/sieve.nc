// A growing vector, then reads and writes in order and with steps.
graft std::collections::Vec;

rite main() {
    vessel n = 20000000;
    vessel mut marks: Vec[int] = Vec::new();
    for _ in 0..n {
        marks.push(1);
    }
    vessel mut i = 2;
    while i * i < n {
        if marks[i] == 1 {
            vessel mut j = i * i;
            while j < n {
                marks[j] = 0;
                j = j + i;
            }
        }
        i = i + 1;
    }
    vessel mut count = 0;
    for k in 2..n {
        count = count + marks[k];
    }
    io::println(count);
}
