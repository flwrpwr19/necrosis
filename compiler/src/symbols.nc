// Resolves every project of a manifest and writes its names as text, in the
// format of `necrosis dump symbols`.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft arena;
graft imports;
graft lesion;
graft project;
graft tree;

rite position(rows: &Vec[int], row: int) -> str {
    vessel tome = rows[row + arena::PLACE];
    return fmt::format("{} {} {}", rows[tome + arena::ID], rows[row + arena::START], rows[row + arena::END]);
}

rite show(rows: &Vec[int], target: int) -> str {
    return fmt::format("symbol {}", rows[target + arena::SYMBOL_ID]);
}

rite print_symbols(names: &Vec[str], rows: &Vec[int]) {
    vessel mut symbol = rows[arena::SYMBOLS];
    while symbol != arena::NONE {
        io::println(fmt::format("symbol {} {} {} {}", rows[symbol + arena::SYMBOL_ID], tree::name(rows[symbol + arena::SORT]), names[rows[symbol + arena::NAME]], position(rows, symbol)));
        symbol = rows[symbol + arena::NEXT];
    }
    symbol = rows[arena::SYMBOLS];
    while symbol != arena::NONE {
        vessel mut variant = rows[symbol + arena::MEMBERS];
        while variant != arena::NONE {
            io::println(fmt::format("member {} {} {}", rows[symbol + arena::SYMBOL_ID], rows[variant + arena::ORDINAL], names[rows[variant + arena::NAME]]));
            variant = rows[variant + arena::NEXT];
        }
        symbol = rows[symbol + arena::NEXT];
    }
}

rite print_exports(names: &Vec[str], rows: &Vec[int]) {
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        vessel mut binding = rows[tome + arena::BINDINGS];
        while binding != arena::NONE {
            if rows[binding + arena::EXPOSED] == 1 {
                io::println(fmt::format("export {} {} {}", rows[tome + arena::ID], names[rows[binding + arena::NAME]], show(rows, rows[binding + arena::TARGET])));
            }
            binding = rows[binding + arena::NEXT];
        }
        tome = rows[tome + arena::NEXT];
    }
}

rite comes_after(rows: &Vec[int], left: int, right: int) -> bool {
    vessel left_tome = rows[left + arena::PLACE];
    vessel right_tome = rows[right + arena::PLACE];
    if left_tome != right_tome {
        return left_tome > right_tome;
    }
    return rows[left + arena::START] > rows[right + arena::START];
}

// The lesions by tome and start. Merging keeps equal ones in the order they were
// found, and tomes are added in order, so their rows compare like their numbers.
rite sorted_lesions(rows: &Vec[int]) -> Vec[int] {
    vessel mut sorted = Vec::new();
    vessel mut row = rows[arena::LESIONS];
    while row != arena::NONE {
        sorted.push(row);
        row = rows[row + arena::NEXT];
    }
    vessel count = sorted.len();
    vessel mut width = 1;
    while width < count {
        vessel mut merged = Vec::new();
        vessel mut start = 0;
        while start < count {
            vessel middle = if start + width < count {
                start + width
            } else {
                count
            };
            vessel end = if middle + width < count {
                middle + width
            } else {
                count
            };
            vessel mut left = start;
            vessel mut right = middle;
            while left < middle || right < end {
                if right == end || left < middle && !comes_after(rows, sorted[left], sorted[right]) {
                    merged.push(sorted[left]);
                    left = left + 1;
                } else {
                    merged.push(sorted[right]);
                    right = right + 1;
                }
            }
            start = end;
        }
        sorted = merged;
        width = width * 2;
    }
    return sorted;
}

rite print_lesions(texts: &Vec[str], names: &Vec[str], rows: &Vec[int]) {
    vessel lesions = sorted_lesions(rows);
    for i in 0..lesions.len() {
        vessel row = lesions[i];
        vessel place = position(rows, row);
        vessel text = &texts[rows[rows[row + arena::PLACE] + arena::ID]];
        vessel start = rows[row + arena::START];
        vessel end = rows[row + arena::END];
        vessel fault = rows[row + arena::FAULT];
        vessel detail = rows[row + arena::DETAIL];
        if rows[row] == arena::LEXICAL {
            io::println(lesion::lexical(place, text, fault, start, end));
        } else if rows[row] == arena::SYNTACTIC {
            io::println(lesion::syntactic(place, text, fault, rows[row + arena::EXPECTED], detail, start, end));
        } else {
            io::println(lesion::naming(place, fault, names[detail]));
        }
        vessel mut span = rows[row + arena::RECKONING];
        while span != arena::NONE {
            io::println(fmt::format("  reckoning {}", position(rows, span)));
            span = rows[span + arena::NEXT];
        }
    }
}

/// Write every project of the manifest at this path.
expose rite write(path: str) -> Result[void, str] {
    vessel lines = io::read_to_string(path)?.split("\n");
    vessel mut at = 0;
    while at < lines.len() && lines[at].len() != 0 {
        if !project::is_heading(&lines[at]) {
            return Err(project::malformed(&lines[at]));
        }
        vessel heading = at;
        vessel mut texts = Vec::new();
        vessel mut ids = Map::new();
        vessel mut names = Vec::new();
        vessel mut tokens = Vec::new();
        vessel mut nodes = tree::create();
        vessel mut rows = arena::create();
        vessel mut links = Map::new();
        at = project::load(&lines, at + 1, &mut texts, &mut ids, &mut names, &mut tokens, &mut nodes, &mut rows, &mut links)?;
        imports::declare(&mut ids, &mut names, &tokens, &nodes, &mut rows, &mut links);

        io::println(lines[heading]);
        print_symbols(&names, &rows);
        print_exports(&names, &rows);
        print_lesions(&texts, &names, &rows);
    }
    return Ok(());
}
