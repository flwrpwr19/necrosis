// Cut a text into words and count each word in a map.
graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;

rite main() {
    vessel mut text = "";
    for i in 0..2000 {
        text = fmt::format("{}word{} ", text, i * 7919 % 1009);
    }
    vessel mut counts: Map[str, int] = Map::new();
    for _ in 0..500 {
        vessel words: Vec[str] = text.split(" ");
        for i in 0..words.len() - 1 {
            vessel old = match counts.get(words[i]) {
                Some(count) => *count,
                None => 0,
            };
            counts.insert(words[i], old + 1);
        }
    }
    vessel mut sum = 0;
    for i in 0..1009 {
        match counts.get(fmt::format("word{}", i)) {
            Some(count) => {
                sum = (sum * 31 + *count) % 1000003;
            },
            None => {},
        }
    }
    io::println(counts.len());
    io::println(sum);
}
