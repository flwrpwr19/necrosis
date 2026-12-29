graft std::collections::Vec;
graft std::io;

rite heaviest(weights: &Vec[int]) -> Option[int] {
    if weights.is_empty() {
        return None;
    }
    vessel mut best = weights[0];
    for weight in weights {
        if *weight > best {
            best = *weight;
        }
    }
    return Some(best);
}

rite main() {
    vessel mut weights: Vec[int] = Vec::new();
    match heaviest(&weights) {
        Some(grams) => io::println(grams),
        None => io::println("nothing weighed"),
    }

    weights.push(120);
    weights.push(1500);
    match heaviest(&weights) {
        Some(grams) => io::println(grams),
        None => io::println("nothing weighed"),
    }
}
