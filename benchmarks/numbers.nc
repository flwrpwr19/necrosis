// A map from numbers to numbers: 100,003 keys and 10 million reads and inserts.
graft std::collections::Map;

rite main() {
    vessel mut counts: Map[int, int] = Map::new();
    for i in 0..10000000 {
        vessel key = i * 7919 % 100003;
        vessel old = match counts.get(key) {
            Some(value) => *value,
            None => 0,
        };
        counts.insert(key, old + 1);
    }
    vessel mut sum = 0;
    for key in 0..200000 {
        match counts.get(key) {
            Some(value) => {
                sum = (sum * 31 + *value) % 1000003;
            },
            None => {},
        }
    }
    io::println(counts.len());
    io::println(sum);
}
