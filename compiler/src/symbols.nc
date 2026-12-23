// Resolves every project of a manifest and writes its names as text, in the
// format of `necrosis dump symbols`.

graft std::collections::Map;
graft std::collections::Vec;
graft std::fmt;
graft std::io;
graft arena;
graft imports;
graft kind;
graft lesion;
graft project;
graft scope;
graft tree;

rite position(rows: &Vec[int], row: int) -> str {
    vessel tome = rows[row + arena::PLACE];
    return fmt::format("{} {} {}", rows[tome + arena::ID], rows[row + arena::START], rows[row + arena::END]);
}

// The path that starts at this token, or a negative name.
rite words(names: &Vec[str], tokens: &Vec[int], first: int) -> str {
    if first < 0 {
        return names[0 - first];
    }
    vessel mut path = names[tokens[first * project::TOKEN + 3]];
    vessel mut word = first;
    while tokens[(word + 1) * project::TOKEN] == kind::PATH_SEP {
        word = word + 2;
        path = fmt::format("{}::{}", path, names[tokens[word * project::TOKEN + 3]]);
    }
    return path;
}

rite show(names: &Vec[str], rows: &Vec[int], target: int) -> str {
    if target < 0 {
        return fmt::format("builtin {}", names[0 - target]);
    }
    if rows[target] == arena::TOME {
        return fmt::format("tome {}", rows[target + arena::ID]);
    }
    if rows[target] == arena::VARIANT {
        return fmt::format("variant {} {}", rows[rows[target + arena::ENUM] + arena::SYMBOL_ID], rows[target + arena::ORDINAL]);
    }
    return fmt::format("symbol {}", rows[target + arena::SYMBOL_ID]);
}

rite sort_name(sort: int) -> str {
    if sort == arena::LOCAL {
        return "Local";
    }
    return tree::name(sort);
}

rite print_symbols(names: &Vec[str], rows: &Vec[int]) {
    vessel mut symbol = rows[arena::SYMBOLS];
    while symbol != arena::NONE {
        io::println(fmt::format("symbol {} {} {} {}", rows[symbol + arena::SYMBOL_ID], sort_name(rows[symbol + arena::SORT]), names[rows[symbol + arena::NAME]], position(rows, symbol)));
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

rite print_references(names: &Vec[str], tokens: &Vec[int], rows: &Vec[int], label: str, list: int) {
    vessel mut row = rows[list];
    while row != arena::NONE {
        io::println(fmt::format("{} {} {} {}", label, words(names, tokens, rows[row + arena::WORDS]), position(rows, row), show(names, rows, rows[row + arena::TARGET])));
        row = rows[row + arena::NEXT];
    }
}

rite print_binding(names: &Vec[str], rows: &Vec[int], label: str, tome: int, binding: int) {
    io::println(fmt::format("{} {} {} {}", label, rows[tome + arena::ID], names[rows[binding + arena::NAME]], show(names, rows, rows[binding + arena::TARGET])));
}

rite print_bindings(names: &Vec[str], rows: &Vec[int]) {
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        vessel mut binding = rows[tome + arena::BINDINGS];
        while binding != arena::NONE {
            if rows[binding] == arena::IMPORT {
                print_binding(names, rows, "binding", tome, binding);
            }
            binding = rows[binding + arena::NEXT];
        }
        tome = rows[tome + arena::NEXT];
    }
}

rite print_exports(names: &Vec[str], rows: &Vec[int]) {
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        vessel mut binding = rows[tome + arena::BINDINGS];
        while binding != arena::NONE {
            if rows[binding + arena::EXPOSED] == 1 {
                print_binding(names, rows, "export", tome, binding);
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

rite print_lesions(texts: &Vec[str], names: &Vec[str], tokens: &Vec[int], rows: &Vec[int]) {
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
        } else if lesion::has_path(fault) {
            io::println(lesion::naming(place, fault, words(names, tokens, detail)));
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

// Resolve the bodies of every tome without a syntax error. A surface or a design
// token stops the project: the result is its place, or an empty text.
rite resolve_bodies(tokens: &Vec[int], nodes: &Vec[int], rows: &mut Vec[int], links: &mut Map[int, int]) -> str {
    vessel mut tome = rows[arena::TOMES];
    while tome != arena::NONE {
        if rows[tome + arena::BROKEN] == 0 {
            vessel refused = scope::walk(tokens, nodes, &mut *rows, &mut *links, tome);
            if refused != tree::NONE {
                vessel (start, end) = project::place(tokens, nodes, refused);
                return fmt::format("{} {} {}", rows[tome + arena::ID], start, end);
            }
        }
        tome = rows[tome + arena::NEXT];
    }
    return "";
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
        imports::bind(&tokens, &nodes, &mut rows, &mut links);

        vessel refused = resolve_bodies(&tokens, &nodes, &mut rows, &mut links);

        io::println(lines[heading]);
        if refused.len() != 0 {
            io::println(fmt::format("refused {}", refused));
            continue;
        }
        print_symbols(&names, &rows);
        print_references(&names, &tokens, &rows, "import", arena::IMPORTS);
        print_bindings(&names, &rows);
        print_exports(&names, &rows);
        print_references(&names, &tokens, &rows, "use", arena::USES);
        print_lesions(&texts, &names, &tokens, &rows);
    }
    return Ok(());
}
