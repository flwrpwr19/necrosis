// Finds what each symbol means across all objects, and which parts a program uses.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft macho_read;

// Whether a symbol says where something is, for all objects.
rite is_definition(symbols: &Vec[int], symbol: int) -> bool {
    return symbols[symbol * macho_read::SYMBOL + macho_read::SCOPE] == macho_read::ALL && symbols[symbol * macho_read::SYMBOL + macho_read::SYMBOL_PART] != macho_read::NONE;
}

// Whether a symbol says more about its name than the one that was found before: any
// definition does, and a larger common one, as an undefined one has no size.
rite is_better(symbols: &Vec[int], symbol: int, before: int) -> bool {
    if is_definition(symbols, before) {
        return false;
    }
    return is_definition(symbols, symbol) || symbols[symbol * macho_read::SYMBOL + macho_read::SYMBOL_SIZE] > symbols[before * macho_read::SYMBOL + macho_read::SYMBOL_SIZE];
}

// Find the symbol that each name for all objects means: the definition, else the largest
// common one, else the first of those that are undefined.
rite find_names(symbols: &Vec[int], names: &Vec[str], found: &mut Map[str, int]) -> Result[int, str] {
    for i in 0..names.len() {
        if symbols[i * macho_read::SYMBOL + macho_read::SCOPE] == macho_read::OWN {
            continue;
        }
        vessel before = symbol_of(&*found, names[i]);
        if before != macho_read::NONE && is_definition(symbols, before) && is_definition(symbols, i) {
            return Err(fmt::format("two definitions of {}", names[i]));
        }
        if before == macho_read::NONE || is_better(symbols, i, before) {
            found.insert(names[i], i);
        }
    }
    return Ok(0);
}

rite symbol_of(found: &Map[str, int], name: str) -> int {
    return match found.get(name) {
        Some(symbol) => *symbol,
        None => macho_read::NONE,
    };
}

// Sort symbols by the bytes of their names, in n log n steps.
rite sort(order: &Vec[int], names: &Vec[str]) -> Vec[int] {
    vessel mut sorted = Vec::new();
    for i in 0..order.len() {
        sorted.push(order[i]);
    }
    vessel mut run = 1;
    while run < order.len() {
        vessel mut merged = Vec::new();
        while merged.len() < order.len() {
            vessel mut left = merged.len();
            vessel mut middle = left + run;
            if middle > order.len() {
                middle = order.len();
            }
            vessel mut right = middle;
            vessel mut end = middle + run;
            if end > order.len() {
                end = order.len();
            }
            while left < middle || right < end {
                if left < middle && (right == end || names[sorted[left]] <= names[sorted[right]]) {
                    merged.push(sorted[left]);
                    left = left + 1;
                } else {
                    merged.push(sorted[right]);
                    right = right + 1;
                }
            }
        }
        sorted = merged;
        run = run * 2;
    }
    return sorted;
}

/// Find the parts that `_main` reaches. `kept` gets them in order of file and place.
/// `outside` gets the names that these parts use and no object defines, sorted by their
/// bytes. `targets` gets for each symbol the one that it means across all objects, or
/// `-1 - n` for the name `n` of `outside`. An undefined symbol that no kept part uses is no
/// error, and means one that is undefined.
expose rite from_main(parts: &Vec[int], symbols: &Vec[int], names: &Vec[str], fixes: &Vec[int], targets: &mut Vec[int], kept: &mut Vec[int], outside: &mut Vec[str]) -> Result[int, str] {
    vessel mut found = Map::new();
    find_names(symbols, names, &mut found)?;
    for i in 0..names.len() {
        if symbols[i * macho_read::SYMBOL + macho_read::SCOPE] == macho_read::OWN {
            targets.push(i);
        } else {
            targets.push(symbol_of(&found, names[i]));
        }
    }
    vessel start = symbol_of(&found, "_main");
    if start == macho_read::NONE || !is_definition(symbols, start) {
        return Err("no definition of _main");
    }
    vessel first = symbols[start * macho_read::SYMBOL + macho_read::SYMBOL_PART];
    if parts[first * macho_read::PART + macho_read::ROOM] != macho_read::CODE {
        return Err("the symbol _main, which is no code");
    }

    vessel mut is_kept = Vec::new();
    for _ in 0..parts.len() / macho_read::PART {
        is_kept.push(false);
    }
    vessel mut is_used = Vec::new();
    for _ in 0..names.len() {
        is_used.push(false);
    }
    vessel mut used = Vec::new();
    vessel mut waiting = Vec::new();
    is_kept[first] = true;
    waiting.push(first);
    while waiting.len() > 0 {
        vessel row = waiting[waiting.len() - 1] * macho_read::PART;
        waiting.pop();
        vessel fix = parts[row + macho_read::FIRST_FIX];
        for i in fix..fix + parts[row + macho_read::FIX_COUNT] {
            vessel target = targets[fixes[i * macho_read::FIX + macho_read::FIX_SYMBOL]];
            vessel part = symbols[target * macho_read::SYMBOL + macho_read::SYMBOL_PART];
            if part == macho_read::NONE {
                if !is_used[target] {
                    is_used[target] = true;
                    used.push(target);
                }
            } else if !is_kept[part] {
                is_kept[part] = true;
                waiting.push(part);
            }
        }
    }
    for part in 0..is_kept.len() {
        if is_kept[part] {
            kept.push(part);
        }
    }

    vessel sorted = sort(&used, names);
    vessel mut numbers = Vec::new();
    for _ in 0..names.len() {
        numbers.push(0);
    }
    for i in 0..sorted.len() {
        outside.push(names[sorted[i]]);
        numbers[sorted[i]] = -1 - i;
    }
    for i in 0..targets.len() {
        if is_used[targets[i]] {
            targets[i] = numbers[targets[i]];
        }
    }
    return Ok(0);
}
