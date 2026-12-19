graft std::io;
graft std::collections::Vec;

rite read_line(number: &mut int) -> str {
    while true {
        match io::read_line() {
            Ok(raw) => {
                if raw == "" {
                    return "";
                } * number = *number + 1;
                vessel line = raw.trim();
                if line != "" {
                    return line;
                }
            },
            Err(error) => panic("MIR input: {}", error),
        }
    }
    return "";
}

rite integer(word: str, line: int) -> int {
    match word.parse() {
        Some(number) => return number,
        None => panic("MIR line {}: invalid integer", line),
    }
}

rite natural(word: str, line: int) -> int {
    vessel number = integer(word, line);
    if number < 0 {
        panic("MIR line {}: expected a nonnegative integer", line);
    }
    return number;
}

rite span(word: str, line: int) {
    vessel positions = word.split(":");
    if positions.len() != 3 {
        panic("MIR line {}: expected file:start:end", line);
    }
    vessel file = natural(positions[0], line);
    vessel first = natural(positions[1], line);
    vessel last = natural(positions[2], line);
    if file > 4294967295 || first > last || last > 4294967295 {
        panic("MIR line {}: invalid source span", line);
    }
}

rite heading(line: str, number: int) -> int {
    vessel words = line.split(" ");
    if words.len() != 5 || words[0] != "rite" || words[3] == "" {
        panic("MIR line {}: expected rite header", number);
    }
    vessel _symbol = natural(words[1], number);
    span(words[4], number);
    return natural(words[2], number);
}

rite instruction(words: &Vec[str], line: int) {
    if words.len() < 3 {
        panic("MIR line {}: missing instruction", line);
    }
    span(words[1], line);
    vessel op = words[2];
    vessel size = words.len();
    vessel arity = match op {
        "drop_owned" => 4,
        "string" => 5,
        "load" => 5,
        "store" => 5,
        "borrow_local" => 5,
        "load_ref" => 5,
        "store_ref" => 5,
        "take_owned" => 5,
        "read_owned" => 5,
        "neg" => 5,
        "not" => 5,
        "add" => 6,
        "sub" => 6,
        "mul" => 6,
        "div" => 6,
        "rem" => 6,
        "eq" => 6,
        "ne" => 6,
        "lt" => 6,
        "le" => 6,
        "gt" => 6,
        "ge" => 6,
        "owned_vec" => 7,
        "call" => -5,
        "owned_collection" => -6,
        _ => panic("MIR line {}: unknown instruction {}", line, op),
    };
    if (arity > 0 && size != arity) || (arity < 0 && size < -arity) {
        panic("MIR line {}: wrong instruction arity", line);
    }
}

rite edge(word: str, line: int, largest: &mut int) {
    vessel target = natural(word, line);
    if target == 0 {
        panic("MIR line {}: edge enters the entry block", line);
    }
    if target > *largest {
        *largest = target;
    }
}

rite terminator(words: &Vec[str], line: int, largest: &mut int) {
    vessel op = words[0];
    vessel size = words.len();
    match op {
        "extern" => {
            if size == 1 {
                return;
            }
        },
        "panic" => {
            if size == 2 {
                return;
            }
        },
        "return" => {
            if size == 1 || size == 2 {
                return;
            }
        },
        "jump" => {
            if size == 2 {
                edge(words[1], line, &mut *largest);
                return;
            }
        },
        "branch" => {
            if size == 4 {
                edge(words[2], line, &mut *largest);
                edge(words[3], line, &mut *largest);
                return;
            }
        },
        "switch" => {
            if size >= 3 && size % 2 == 1 {
                edge(words[2], line, &mut *largest);
                vessel mut index = 3;
                while index < size {
                    vessel _key = integer(words[index], line);
                    edge(words[index + 1], line, &mut *largest);
                    index = index + 2;
                }
                return;
            }
        },
        _ => panic("MIR line {}: unknown terminator {}", line, op),
    }
    panic("MIR line {}: wrong terminator arity", line);
}

rite required_line(cursor: &mut int) -> str {
    vessel line = read_line(&mut *cursor);
    if line == "" {
        panic("MIR line {}: unexpected end of MIR", *cursor + 1);
    }
    return line;
}

rite read_rite(parameters: int, cursor: &mut int) -> int {
    vessel name = required_line(&mut *cursor);
    match name.slice(0, 5) {
        Some(prefix) => {
            if prefix != "name " {
                panic("MIR line {}: expected rite name", *cursor);
            }
        },
        None => panic("MIR line {}: expected rite name", *cursor),
    }
    vessel locals = required_line(&mut *cursor).split(" ");
    if locals[0] != "locals" || locals.len() - 1 < parameters {
        panic("MIR line {}: invalid locals table", *cursor);
    }
    vessel temps = required_line(&mut *cursor).split(" ");
    if temps[0] != "temps" {
        panic("MIR line {}: expected temps table", *cursor);
    }

    vessel mut blocks = 0;
    vessel mut largest = 0;
    vessel mut line = required_line(&mut *cursor);
    while line == "block" {
        blocks = blocks + 1;
        vessel mut words = required_line(&mut *cursor).split(" ");
        while words[0] == "at" {
            instruction(&words, *cursor);
            words = required_line(&mut *cursor).split(" ");
        }
        terminator(&words, *cursor, &mut largest);
        line = required_line(&mut *cursor);
    }
    if line != "end" || blocks == 0 {
        panic("MIR line {}: expected block or end", *cursor);
    }
    if largest >= blocks {
        panic("MIR line {}: block target out of range", *cursor);
    }
    return blocks;
}

rite main() {
    vessel mut cursor = 0;
    if required_line(&mut cursor) != "mir 1" {
        panic("MIR line {}: expected MIR format version 1", cursor);
    }
    vessel mut line = read_line(&mut cursor);
    vessel mut rites = 0;
    vessel mut blocks = 0;
    while line != "" {
        vessel parameters = heading(line, cursor);
        blocks = blocks + read_rite(parameters, &mut cursor);
        rites = rites + 1;
        line = read_line(&mut cursor);
    }
    io::println("MIR structure accepted");
    io::println(rites);
    io::println(blocks);
}
