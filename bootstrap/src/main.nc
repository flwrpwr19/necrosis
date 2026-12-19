graft std::io;

extern "C" rite bootstrap_next_line() -> int;
extern "C" rite bootstrap_field_count() -> int;
extern "C" rite bootstrap_keyword(index: int) -> int;
extern "C" rite bootstrap_colons(index: int) -> int;
extern "C" rite bootstrap_parse_int(index: int, component: int) -> int;
extern "C" rite bootstrap_integer() -> int;

// Lexical categories shared with stream.c. Arity and structural rules live here.
fossil MIR: int = 1;
fossil RITE: int = 2;
fossil NAME: int = 3;
fossil LOCALS: int = 4;
fossil TEMPS: int = 5;
fossil BLOCK: int = 6;
fossil END: int = 7;
fossil AT: int = 8;
fossil EXTERN: int = 9;
fossil PANIC: int = 10;
fossil RETURN: int = 11;
fossil JUMP: int = 12;
fossil BRANCH: int = 13;
fossil SWITCH: int = 14;
fossil DROP_OWNED: int = 15;
fossil UNARY_OR_SLOT: int = 16;
fossil BINARY: int = 17;
fossil OWNED_VEC: int = 18;
fossil CALL: int = 19;
fossil OWNED_COLLECTION: int = 20;
fossil ONE: int = 21;

rite next_line(number: &mut int) -> int {
    while true {
        vessel status = bootstrap_next_line();
        if status == 0 {
            return 0;
        } * number = *number + 1;
        if status == -2 {
            panic("MIR line {}: invalid UTF-8 or NUL byte", *number);
        }
        if status < 0 {
            panic("MIR line {}: could not read input", *number);
        }
        if bootstrap_field_count() != 0 {
            return bootstrap_keyword(0);
        }
    }
    return 0;
}

rite required_line(cursor: &mut int) -> int {
    vessel kind = next_line(&mut *cursor);
    if bootstrap_field_count() == 0 {
        panic("MIR line {}: unexpected end of MIR", *cursor + 1);
    }
    return kind;
}

rite integer(field: int, component: int, line: int) -> int {
    if bootstrap_parse_int(field, component) == 0 {
        panic("MIR line {}: invalid integer", line);
    }
    return bootstrap_integer();
}

rite natural(field: int, component: int, line: int) -> int {
    vessel number = integer(field, component, line);
    if number < 0 {
        panic("MIR line {}: expected a nonnegative integer", line);
    }
    return number;
}

rite span(field: int, line: int) {
    if bootstrap_colons(field) != 2 {
        panic("MIR line {}: expected file:start:end", line);
    }
    vessel file = natural(field, 0, line);
    vessel first = natural(field, 1, line);
    vessel last = natural(field, 2, line);
    if file > 4294967295 || first > last || last > 4294967295 {
        panic("MIR line {}: invalid source span", line);
    }
}

rite heading(kind: int, line: int) -> int {
    if kind != RITE || bootstrap_field_count() != 5 {
        panic("MIR line {}: expected rite header", line);
    }
    vessel _symbol = natural(1, -1, line);
    span(4, line);
    return natural(2, -1, line);
}

rite instruction(line: int) {
    vessel size = bootstrap_field_count();
    if size < 3 {
        panic("MIR line {}: missing instruction", line);
    }
    span(1, line);
    vessel op = bootstrap_keyword(2);
    if (op == DROP_OWNED && size == 4) || (op == UNARY_OR_SLOT && size == 5) || (op == BINARY && size == 6) || (op == OWNED_VEC && size == 7) || (op == CALL && size >= 5) || (op == OWNED_COLLECTION && size >= 6) {
        return;
    }
    if op < DROP_OWNED || op > OWNED_COLLECTION {
        panic("MIR line {}: unknown instruction", line);
    }
    panic("MIR line {}: wrong instruction arity", line);
}

rite edge(field: int, line: int, largest: &mut int) {
    vessel target = natural(field, -1, line);
    if target == 0 {
        panic("MIR line {}: edge enters the entry block", line);
    }
    if target > *largest {
        *largest = target;
    }
}

rite terminator(op: int, line: int, largest: &mut int) {
    vessel size = bootstrap_field_count();
    if (op == EXTERN && size == 1) || (op == PANIC && size == 2) || (op == RETURN && (size == 1 || size == 2)) {
        return;
    }
    if op == JUMP && size == 2 {
        edge(1, line, &mut *largest);
        return;
    }
    if op == BRANCH && size == 4 {
        edge(2, line, &mut *largest);
        edge(3, line, &mut *largest);
        return;
    }
    if op == SWITCH && size >= 3 && size % 2 == 1 {
        edge(2, line, &mut *largest);
        vessel mut index = 3;
        while index < size {
            vessel _key = integer(index, -1, line);
            edge(index + 1, line, &mut *largest);
            index = index + 2;
        }
        return;
    }
    if op < EXTERN || op > SWITCH {
        panic("MIR line {}: unknown terminator", line);
    }
    panic("MIR line {}: wrong terminator arity", line);
}

rite read_rite(parameters: int, cursor: &mut int) -> int {
    if required_line(&mut *cursor) != NAME || bootstrap_field_count() < 2 {
        panic("MIR line {}: expected rite name", *cursor);
    }
    if required_line(&mut *cursor) != LOCALS || bootstrap_field_count() - 1 < parameters {
        panic("MIR line {}: invalid locals table", *cursor);
    }
    if required_line(&mut *cursor) != TEMPS {
        panic("MIR line {}: expected temps table", *cursor);
    }
    vessel mut blocks = 0;
    vessel mut largest = 0;
    vessel mut kind = required_line(&mut *cursor);
    while kind == BLOCK && bootstrap_field_count() == 1 {
        blocks = blocks + 1;
        kind = required_line(&mut *cursor);
        while kind == AT {
            instruction(*cursor);
            kind = required_line(&mut *cursor);
        }
        terminator(kind, *cursor, &mut largest);
        kind = required_line(&mut *cursor);
    }
    if kind != END || bootstrap_field_count() != 1 || blocks == 0 {
        panic("MIR line {}: expected block or end", *cursor);
    }
    if largest >= blocks {
        panic("MIR line {}: block target out of range", *cursor);
    }
    return blocks;
}

rite main() {
    vessel mut cursor = 0;
    if required_line(&mut cursor) != MIR || bootstrap_field_count() != 2 || bootstrap_keyword(1) != ONE {
        panic("MIR line {}: expected MIR format version 1", cursor);
    }
    vessel mut kind = next_line(&mut cursor);
    vessel mut rites = 0;
    vessel mut blocks = 0;
    while bootstrap_field_count() != 0 {
        vessel parameters = heading(kind, cursor);
        blocks = blocks + read_rite(parameters, &mut cursor);
        rites = rites + 1;
        kind = next_line(&mut cursor);
    }
    io::println("MIR structure accepted");
    io::println(rites);
    io::println(blocks);
}
