graft std::io;
graft flow::reset_flow;
graft flow::start_block;
graft flow::record_edge;
graft flow::record_use;
graft flow::record_definition;
graft flow::verify_flow;
graft flow::record_frame_borrow;
graft flow::record_borrow_local;
graft flow::record_borrow_return;
graft flow::record_allocation;
graft flow::record_reference_write;
graft flow::record_field_write;
graft flow::record_field_read;
graft flow::record_call_loan;
graft flow::read_local;
graft flow::initialize_local;
graft flow::clear_local;
graft flow::read_owner_temp;
graft flow::initialize_owner_temp;
graft flow::clear_owner_temp;

extern "C" rite bootstrap_borrow_index() -> int;
extern "C" rite bootstrap_borrow_begin(symbol: int, line: int) -> int;
extern "C" rite bootstrap_borrow_call(symbol: int) -> int;
extern "C" rite bootstrap_borrow_argument(parameter: int) -> int;
extern "C" rite bootstrap_borrow_next() -> int;

extern "C" rite bootstrap_switch_keys(type_tag: int) -> int;
extern "C" rite bootstrap_string_valid() -> int;
extern "C" rite bootstrap_emit_requested() -> int;
extern "C" rite bootstrap_emit_begin() -> int;
extern "C" rite bootstrap_capture_import_name() -> int;
extern "C" rite bootstrap_valid_export_name() -> int;
extern "C" rite bootstrap_index_export() -> int;
extern "C" rite bootstrap_unique_exports() -> int;
extern "C" rite bootstrap_emit_export(symbol: int, parameters: int, result: int) -> int;
extern "C" rite bootstrap_emit_import(symbol: int, parameters: int, result: int) -> int;
extern "C" rite bootstrap_emit_entry_name() -> int;
extern "C" rite bootstrap_emit_rite(symbol: int, parameters: int, result: int, entry: int) -> int;
extern "C" rite bootstrap_emit_block(block: int);
extern "C" rite bootstrap_emit_instruction() -> int;
extern "C" rite bootstrap_emit_terminator(kind: int) -> int;
extern "C" rite bootstrap_emit_end_rite();
extern "C" rite bootstrap_emit_finish() -> int;

extern "C" rite bootstrap_flow_close();

extern "C" rite bootstrap_next_line() -> int;
extern "C" rite bootstrap_field_count() -> int;
extern "C" rite bootstrap_keyword(index: int) -> int;
extern "C" rite bootstrap_colons(index: int) -> int;
extern "C" rite bootstrap_parse_int(index: int, component: int) -> int;
extern "C" rite bootstrap_integer() -> int;

extern "C" rite bootstrap_slot_reset(table: int, count: int) -> int;
extern "C" rite bootstrap_slot_get(table: int, index: int) -> int;
extern "C" rite bootstrap_slot_set(table: int, index: int, value: int) -> int;
extern "C" rite bootstrap_tissue(index: int) -> int;
extern "C" rite bootstrap_nested(index: int) -> int;
extern "C" rite bootstrap_referent(tag: int) -> int;
extern "C" rite bootstrap_reference_for(tag: int) -> int;
extern "C" rite bootstrap_owned_payload(tag: int) -> int;
extern "C" rite bootstrap_counted(tag: int) -> int;
extern "C" rite bootstrap_operand(index: int) -> int;
extern "C" rite bootstrap_through(index: int) -> int;

extern "C" rite bootstrap_prepare_input() -> int;
extern "C" rite bootstrap_replay_input() -> int;
extern "C" rite bootstrap_close_input();
extern "C" rite bootstrap_add_signature(symbol: int, parameters: int, result: int) -> int;
extern "C" rite bootstrap_sort_signatures() -> int;
extern "C" rite bootstrap_record_op(index: int) -> int;
extern "C" rite bootstrap_check_intrinsic(form: int, name: int, result: int, first: int, second: int, third: int) -> int;
extern "C" rite bootstrap_rite_callee(field: int) -> int;
extern "C" rite bootstrap_select_signature(symbol: int) -> int;
extern "C" rite bootstrap_signature_tag(index: int) -> int;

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
fossil BORROW_LOCAL: int = 16;
fossil BINARY: int = 17;
fossil OWNED_VEC: int = 18;
fossil CALL: int = 19;
fossil OWNED_COLLECTION: int = 20;
fossil ONE: int = 21;

fossil LOAD: int = 22;
fossil STORE: int = 23;
fossil STRING: int = 24;
fossil NEG: int = 25;
fossil NOT: int = 26;
fossil RELATIONAL: int = 27;
fossil EQUALITY: int = 28;
fossil STORE_REF: int = 29;
fossil UNDERSCORE: int = 30;
fossil LOAD_REF: int = 31;
fossil TAKE_OWNED: int = 32;
fossil READ_OWNED: int = 33;
fossil C_EXPORT: int = 34;
fossil RELEASE: int = 35;
fossil BITWISE: int = 36;
fossil CONVERT: int = 37;
fossil FROM_BYTES: int = 38;
fossil HOLDS: int = 39;

fossil VOID: int = 1;
fossil INT: int = 2;
fossil BOOL: int = 3;
fossil FLOAT: int = 4;
fossil CHAR: int = 5;
fossil STR: int = 6;
fossil LOCAL_RECORD: int = 8;
fossil RESULT: int = 10;
fossil LOCALS_TABLE: int = 0;
fossil TEMPS_TABLE: int = 1;
fossil DEFINED: int = 32768;
fossil INTRINSIC_CALL: int = 0;
fossil OWNED_COLLECTION_CALL: int = 1;
fossil OWNED_VECTOR_CALL: int = 2;

rite refuse_held_collection(line: int) {
    panic("MIR line {}: C code cannot hold a collection inside a record, a list or a map; use `--backend own`", line);
}

rite load_slots(table: int, line: int) -> int {
    vessel count = bootstrap_field_count() - 1;
    if bootstrap_slot_reset(table, count) == 0 {
        panic("MIR line {}: could not allocate slot table", line);
    }
    for index in 0..count {
        vessel type_tag = bootstrap_tissue(index + 1);
        if bootstrap_nested(index + 1) != 0 {
            refuse_held_collection(line);
        }
        if type_tag <= VOID || bootstrap_slot_set(table, index, type_tag) == 0 {
            panic("MIR line {}: invalid slot tissue", line);
        }
    }
    return count;
}

rite slot(table: int, index: int, line: int) -> int {
    vessel type_tag = bootstrap_slot_get(table, index);
    if type_tag < 0 {
        panic("MIR line {}: slot index out of range", line);
    }
    return type_tag;
}

rite operand(field: int, line: int) -> int {
    vessel type_tag = bootstrap_operand(field);
    if type_tag < 0 {
        vessel index = bootstrap_integer();
        vessel declared = slot(TEMPS_TABLE, index, line) % DEFINED;
        if declared > STR && bootstrap_owned_payload(declared) != 0 {
            read_owner_temp(index, line);
        } else {
            record_use(index, line);
        }
        return declared;
    }
    if type_tag == 0 {
        panic("MIR line {}: invalid operand", line);
    }
    return type_tag;
}

rite same_tissue(actual: int, expected: int, line: int) {
    if actual != expected {
        panic("MIR line {}: operand or slot tissue mismatch", line);
    }
}

rite define(type_tag: int, line: int, remaining: &mut int) {
    vessel index = natural(3, -1, line);
    vessel declared = slot(TEMPS_TABLE, index, line);
    if declared >= DEFINED {
        panic("MIR line {}: temporary defined more than once", line);
    }
    if type_tag != 0 {
        same_tissue(declared, type_tag, line);
    }
    if declared > STR && bootstrap_owned_payload(declared) != 0 {
        initialize_owner_temp(index);
    } else {
        record_definition(index, line);
    }
    if bootstrap_slot_set(TEMPS_TABLE, index, declared + DEFINED) == 0 {
        panic("MIR line {}: could not record temporary", line);
    } * remaining = *remaining - 1;
}

rite numeric(type_tag: int) -> bool {
    return type_tag == INT || type_tag == FLOAT;
}

rite binary(op: int, line: int) -> int {
    vessel left = operand(4, line);
    same_tissue(left, operand(5, line), line);
    if op == BINARY && numeric(left) {
        return left;
    }
    if op == BITWISE && left == INT {
        return INT;
    }
    if op == RELATIONAL && (numeric(left) || left == CHAR || left == STR) {
        return BOOL;
    }
    if op == EQUALITY && (numeric(left) || left == CHAR || left == BOOL || left == STR) {
        return BOOL;
    }
    panic("MIR line {}: invalid binary operand tissue", line);
}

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
    vessel fields = bootstrap_field_count();
    if kind != RITE || (fields != 5 && (fields != 6 || bootstrap_keyword(5) != C_EXPORT)) {
        panic("MIR line {}: expected rite header", line);
    }
    vessel _symbol = natural(1, -1, line);
    span(4, line);
    return natural(2, -1, line);
}

rite consume_operand(field: int, line: int, distinct: bool) {
    if bootstrap_operand(field) < 0 {
        vessel index = bootstrap_integer();
        vessel declared = slot(TEMPS_TABLE, index, line) % DEFINED;
        if declared > STR && bootstrap_owned_payload(declared) != 0 {
            clear_owner_temp(index, line, distinct);
        }
    }
}

// All operands are read before the call consumes any owner. Direct rites
// also reject moving the same owned temporary into multiple parameters.
rite consume_arguments(count: int, line: int) {
    for index in 0..count {
        consume_operand(index + 5, line, true);
    }
}

rite result_tissue(line: int) -> int {
    if bootstrap_keyword(3) == UNDERSCORE {
        return VOID;
    }
    return slot(TEMPS_TABLE, natural(3, -1, line), line) % DEFINED;
}

rite optional_operand(field: int, line: int) -> int {
    if field >= bootstrap_field_count() {
        return VOID;
    }
    return operand(field, line);
}

rite is_collection(type_tag: int) -> bool {
    return type_tag > RESULT && bootstrap_counted(type_tag) != 0;
}

rite verify_intrinsic(line: int, check_borrows: bool) -> int {
    if bootstrap_field_count() > 8 {
        panic("MIR line {}: wrong intrinsic argument count", line);
    }
    if bootstrap_keyword(4) == FROM_BYTES {
        panic("MIR line {}: C code cannot make a text from bytes; use `--backend own`", line);
    }
    vessel result = result_tissue(line);
    vessel first = optional_operand(5, line);
    vessel second = optional_operand(6, line);
    vessel third = optional_operand(7, line);
    if bootstrap_check_intrinsic(INTRINSIC_CALL, 4, result, first, second, third) == 0 {
        // Only the call that puts a collection in or takes it out shows it.
        if bootstrap_keyword(4) == HOLDS && (is_collection(result) || is_collection(first) || is_collection(third)) {
            refuse_held_collection(line);
        }
        panic("MIR line {}: invalid intrinsic signature", line);
    }
    // Of the intrinsics, only record_new can produce a local_record.
    if result == LOCAL_RECORD {
        record_allocation(natural(3, -1, line), true);
    }
    if first == LOCAL_RECORD {
        vessel op = bootstrap_record_op(4);
        if op == 1 && third > STR && bootstrap_referent(third) != 0 {
            vessel receiver = reference_temp(5, line);
            record_reference_write(receiver, line);
            if check_borrows {
                vessel source = reference_temp(7, line);
                if bootstrap_parse_int(6, -1) != 0 {
                    record_field_write(receiver, source, bootstrap_integer(), 0, line);
                } else {
                    record_field_write(receiver, source, 0, 1, line);
                }
            }
        }
        if check_borrows && op == 2 && result > STR && bootstrap_referent(result) != 0 {
            vessel receiver = reference_temp(5, line);
            vessel output = natural(3, -1, line);
            if bootstrap_parse_int(6, -1) != 0 {
                record_field_read(receiver, output, bootstrap_integer(), 0, line);
            } else {
                record_field_read(receiver, output, 0, 1, line);
            }
        }
    }
    return result;
}

rite verify_call(line: int, check_borrows: bool) -> int {
    vessel callee = bootstrap_rite_callee(4);
    if callee == -2 {
        panic("MIR line {}: invalid rite symbol", line);
    }
    vessel count = bootstrap_field_count() - 5;
    if callee == -1 {
        return verify_intrinsic(line, check_borrows);
    }
    vessel parameters = bootstrap_select_signature(callee);
    if parameters < 0 {
        panic("MIR line {}: call targets unknown rite {}", line, callee);
    }
    if parameters != count {
        panic("MIR line {}: wrong rite argument count", line);
    }
    for index in 0..count {
        if operand(index + 5, line) != bootstrap_signature_tag(index + 1) {
            panic("MIR line {}: rite argument tissue mismatch", line);
        }
    }
    consume_arguments(count, line);
    vessel result = bootstrap_signature_tag(0);
    if (bootstrap_keyword(3) == UNDERSCORE) != (result == VOID) {
        panic("MIR line {}: call result does not match rite signature", line);
    }
    if result == LOCAL_RECORD {
        record_allocation(natural(3, -1, line), false);
    }
    if check_borrows && (result == LOCAL_RECORD || (result > STR && bootstrap_referent(result) != 0)) {
        if bootstrap_borrow_call(callee) == 0 {
            panic("MIR line {}: could not track borrowed call result", line);
        }
        vessel output = natural(3, -1, line);
        for index in 0..count {
            if bootstrap_borrow_argument(index) != 0 {
                vessel input = reference_temp(index + 5, line);
                record_call_loan(output, input, result == LOCAL_RECORD, bootstrap_signature_tag(index + 1) == LOCAL_RECORD, line);
            }
        }
    }
    return result;
}

rite local_value(index: int, line: int) -> int {
    vessel type_tag = slot(LOCALS_TABLE, index, line);
    read_local(index, line);
    return type_tag;
}

rite owned_payload(type_tag: int, line: int) -> int {
    vessel payload = bootstrap_owned_payload(type_tag);
    if payload == 0 {
        panic("MIR line {}: operation requires an owned slot", line);
    }
    return payload;
}

rite owner(field: int, line: int, needs_value: bool) -> int {
    if bootstrap_through(field) != 0 {
        vessel index = bootstrap_integer();
        if !needs_value {
            panic("MIR line {}: a referenced owner can only be dropped by its own slot", line);
        }
        vessel reference = slot(TEMPS_TABLE, index, line) % DEFINED;
        record_use(index, line);
        return owned_payload(bootstrap_referent(reference), line);
    }
    vessel kind = bootstrap_operand(field);
    if kind < 0 {
        vessel index = bootstrap_integer();
        vessel declared = slot(TEMPS_TABLE, index, line) % DEFINED;
        vessel payload = owned_payload(declared, line);
        if needs_value {
            read_owner_temp(index, line);
        } else {
            clear_owner_temp(index, line, false);
        }
        return payload;
    }
    vessel index = natural(field, -1, line);
    vessel payload = owned_payload(slot(LOCALS_TABLE, index, line), line);
    if needs_value {
        read_local(index, line);
    } else {
        clear_local(index);
    }
    return payload;
}

rite referent(field: int, line: int) -> int {
    vessel type_tag = bootstrap_referent(operand(field, line));
    if type_tag == 0 {
        panic("MIR line {}: operation requires a mutable reference", line);
    }
    return type_tag;
}

rite reference_temp(field: int, line: int) -> int {
    if bootstrap_operand(field) >= 0 {
        panic("MIR line {}: mutable reference must be a temporary", line);
    }
    return bootstrap_integer();
}

rite instruction(line: int, remaining: &mut int, check_borrows: bool) {
    vessel size = bootstrap_field_count();
    if size < 3 {
        panic("MIR line {}: missing instruction", line);
    }
    span(1, line);
    vessel op = bootstrap_keyword(2);
    if op == DROP_OWNED && size == 4 {
        vessel _payload = owner(3, line, false);
        return;
    }
    if op == RELEASE && size == 4 {
        vessel index = natural(3, -1, line);
        if bootstrap_counted(slot(LOCALS_TABLE, index, line)) == 0 {
            panic("MIR line {}: release requires a counted local", line);
        }
        clear_local(index);
        return;
    }
    if op == STORE && size == 5 {
        vessel index = natural(3, -1, line);
        vessel type_tag = operand(4, line);
        same_tissue(type_tag, slot(LOCALS_TABLE, index, line), line);
        if type_tag > STR && bootstrap_owned_payload(type_tag) != 0 {
            consume_operand(4, line, false);
        }
        if type_tag == LOCAL_RECORD || (check_borrows && type_tag > STR && bootstrap_referent(type_tag) != 0) {
            record_borrow_local(index, reference_temp(4, line), true);
        }
        initialize_local(index);
        return;
    }
    if op == STORE_REF && size == 5 {
        vessel type_tag = operand(4, line);
        same_tissue(type_tag, referent(3, line), line);
        if type_tag > STR && bootstrap_owned_payload(type_tag) != 0 {
            consume_operand(4, line, false);
        }
        return;
    }
    if op == LOAD && size == 5 {
        vessel index = natural(4, -1, line);
        vessel type_tag = local_value(index, line);
        if type_tag > STR && bootstrap_owned_payload(type_tag) != 0 {
            panic("MIR line {}: owned locals require take_owned or read_owned", line);
        }
        define(type_tag, line, &mut *remaining);
        if type_tag == LOCAL_RECORD || (check_borrows && type_tag > STR && bootstrap_referent(type_tag) != 0) {
            record_borrow_local(index, natural(3, -1, line), false);
        }
        return;
    }
    if op == STRING && size == 5 {
        if bootstrap_string_valid() == 0 {
            panic("MIR line {}: invalid UTF-8 string literal encoding", line);
        }
        define(STR, line, &mut *remaining);
        return;
    }
    if (op == NEG || op == NOT) && size == 5 {
        vessel type_tag = operand(4, line);
        if (op == NEG && !numeric(type_tag)) || (op == NOT && type_tag != BOOL) {
            panic("MIR line {}: invalid unary operand tissue", line);
        }
        define(type_tag, line, &mut *remaining);
        return;
    }
    if op == CONVERT && size == 5 {
        panic("MIR line {}: C code cannot convert numbers; use `--backend own`", line);
    }
    if (op == BINARY || op == BITWISE || op == RELATIONAL || op == EQUALITY) && size == 6 {
        define(binary(op, line), line, &mut *remaining);
        return;
    }
    if op == BORROW_LOCAL && size == 5 {
        vessel type_tag = bootstrap_reference_for(local_value(natural(4, -1, line), line));
        if type_tag == 0 {
            panic("MIR line {}: local tissue cannot be mutably borrowed", line);
        }
        define(type_tag, line, &mut *remaining);
        if check_borrows {
            record_frame_borrow(natural(3, -1, line));
        }
        return;
    }
    if op == LOAD_REF && size == 5 {
        vessel type_tag = referent(4, line);
        if type_tag > STR && bootstrap_owned_payload(type_tag) != 0 {
            panic("MIR line {}: a referenced owner requires read_owned", line);
        }
        define(type_tag, line, &mut *remaining);
        return;
    }
    if op == TAKE_OWNED && size == 5 {
        vessel index = natural(4, -1, line);
        vessel type_tag = local_value(index, line);
        vessel _payload = owned_payload(type_tag, line);
        clear_local(index);
        define(type_tag, line, &mut *remaining);
        return;
    }
    if op == READ_OWNED && size == 5 {
        define(owner(4, line, true), line, &mut *remaining);
        return;
    }
    if op == CALL && size >= 5 {
        vessel result = verify_call(line, check_borrows);
        if bootstrap_keyword(3) != UNDERSCORE {
            define(result, line, &mut *remaining);
        }
        return;
    }
    if (op == OWNED_VEC && (size == 7 || size == 8)) || (op == OWNED_COLLECTION && size >= 6 && size <= 8) {
        vessel payload = owner(4, line, true);
        vessel result = result_tissue(line);
        vessel mut form = OWNED_COLLECTION_CALL;
        vessel mut first = VOID;
        if op == OWNED_VEC {
            form = OWNED_VECTOR_CALL;
            if bootstrap_keyword(6) != UNDERSCORE {
                first = operand(6, line);
            }
        } else {
            first = optional_operand(6, line);
        }
        vessel second = optional_operand(7, line);
        if bootstrap_check_intrinsic(form, 5, result, payload, first, second) == 0 {
            panic("MIR line {}: invalid owned operation signature", line);
        }
        if result != VOID {
            define(result, line, &mut *remaining);
        }
        return;
    }
    if op < DROP_OWNED || op == ONE || op == UNDERSCORE {
        panic("MIR line {}: unknown instruction", line);
    }
    panic("MIR line {}: wrong instruction arity", line);
}

rite edge(field: int, line: int, largest: &mut int) {
    vessel target = natural(field, -1, line);
    if target == 0 {
        panic("MIR line {}: edge enters the entry block", line);
    }
    record_edge(target);
    if target > *largest {
        *largest = target;
    }
}

rite terminator(op: int, result: int, line: int, largest: &mut int) {
    vessel size = bootstrap_field_count();
    if op == EXTERN && size == 1 {
        return;
    }
    if op == PANIC && size == 2 {
        same_tissue(operand(1, line), STR, line);
        return;
    }
    if op == RETURN && size == 1 {
        same_tissue(VOID, result, line);
        return;
    }
    if op == RETURN && size == 2 {
        same_tissue(operand(1, line), result, line);
        if result == LOCAL_RECORD {
            record_field_read(reference_temp(1, line), -1, 0, 1, line);
        } else if result > STR && bootstrap_referent(result) != 0 {
            record_borrow_return(reference_temp(1, line), line);
        }
        return;
    }
    if op == JUMP && size == 2 {
        edge(1, line, &mut *largest);
        return;
    }
    if op == BRANCH && size == 4 {
        same_tissue(operand(1, line), BOOL, line);
        edge(2, line, &mut *largest);
        edge(3, line, &mut *largest);
        return;
    }
    if op == SWITCH && size >= 3 && size % 2 == 1 {
        vessel type_tag = operand(1, line);
        if type_tag != INT && type_tag != BOOL {
            panic("MIR line {}: invalid switch tissue", line);
        }
        if bootstrap_switch_keys(type_tag) != 1 {
            panic("MIR line {}: invalid or duplicate switch key", line);
        }
        edge(2, line, &mut *largest);
        vessel mut index = 3;
        while index < size {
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

rite read_locals(parameters: int, cursor: &mut int, index_exports: bool) -> int {
    vessel exported = bootstrap_keyword(5) == C_EXPORT;
    if required_line(&mut *cursor) != NAME || bootstrap_field_count() < 2 {
        panic("MIR line {}: expected rite name", *cursor);
    }
    if exported && index_exports {
        if bootstrap_valid_export_name() == 0 {
            panic("MIR line {}: invalid or reserved C export name", *cursor);
        }
        if bootstrap_index_export() == 0 {
            panic("MIR line {}: could not save C export name", *cursor);
        }
    }
    if required_line(&mut *cursor) != LOCALS || bootstrap_field_count() - 1 < parameters {
        panic("MIR line {}: invalid locals table", *cursor);
    }
    return load_slots(LOCALS_TABLE, *cursor);
}

rite read_rite(parameters: int, result: int, cursor: &mut int) -> int {
    vessel exported = bootstrap_keyword(5) == C_EXPORT;
    if exported && result != INT && result != VOID {
        panic("MIR line {}: C export requires an integer/void signature", *cursor);
    }
    vessel locals_count = read_locals(parameters, &mut *cursor, false);
    if exported {
        for index in 0..parameters {
            same_tissue(slot(LOCALS_TABLE, index, *cursor), INT, *cursor);
        }
    }
    if required_line(&mut *cursor) != TEMPS {
        panic("MIR line {}: expected temps table", *cursor);
    }
    vessel temporaries = load_slots(TEMPS_TABLE, *cursor);
    vessel mut remaining = temporaries;
    vessel check_borrows = result == LOCAL_RECORD || (result > STR && bootstrap_referent(result) != 0);
    reset_flow(remaining);
    vessel mut blocks = 0;
    vessel mut largest = 0;
    vessel mut kind = required_line(&mut *cursor);
    while kind == BLOCK && bootstrap_field_count() == 1 {
        start_block();
        blocks = blocks + 1;
        kind = required_line(&mut *cursor);
        vessel body_start = *cursor;
        while kind == AT {
            instruction(*cursor, &mut remaining, check_borrows);
            kind = required_line(&mut *cursor);
        }
        vessel external = kind == EXTERN;
        if external {
            if exported || blocks != 1 || body_start != *cursor || temporaries != 0 || locals_count != parameters || (result != INT && result != VOID) {
                panic("MIR line {}: external C rite requires an integer/void signature and no body", *cursor);
            }
            for index in 0..parameters {
                same_tissue(slot(LOCALS_TABLE, index, *cursor), INT, *cursor);
            }
        }
        terminator(kind, result, *cursor, &mut largest);
        kind = required_line(&mut *cursor);
        if external && kind != END {
            panic("MIR line {}: external C rite cannot have more blocks", *cursor);
        }
    }
    if kind != END || bootstrap_field_count() != 1 || blocks == 0 {
        panic("MIR line {}: expected block or end", *cursor);
    }
    if largest >= blocks {
        panic("MIR line {}: block target out of range", *cursor);
    }
    if remaining != 0 {
        panic("MIR line {}: temporary has no definition", *cursor);
    }
    verify_flow(*cursor, parameters);
    return blocks;
}

rite header(cursor: &mut int) {
    if required_line(&mut *cursor) != MIR || bootstrap_field_count() != 2 || bootstrap_keyword(1) != ONE {
        panic("MIR line {}: expected MIR format version 1", *cursor);
    }
}

rite index_signatures() {
    vessel mut cursor = 0;
    header(&mut cursor);
    vessel mut kind = next_line(&mut cursor);
    while bootstrap_field_count() != 0 {
        vessel parameters = heading(kind, cursor);
        vessel symbol = natural(1, -1, cursor);
        vessel result = bootstrap_tissue(3);
        if result == 0 {
            panic("MIR line {}: invalid return tissue", cursor);
        }
        vessel _locals = read_locals(parameters, &mut cursor, true);
        if bootstrap_add_signature(symbol, parameters, result) == 0 {
            panic("MIR line {}: could not store rite signature", cursor);
        }
        kind = required_line(&mut cursor);
        while kind != END || bootstrap_field_count() != 1 {
            kind = required_line(&mut cursor);
        }
        kind = next_line(&mut cursor);
    }
    if bootstrap_unique_exports() == 0 {
        panic("MIR line {}: duplicate C export name", cursor);
    }
    vessel duplicate = bootstrap_sort_signatures();
    if duplicate >= 0 {
        panic("MIR line {}: duplicate rite symbol {}", cursor, duplicate);
    }
    if bootstrap_borrow_index() == 0 {
        panic("MIR: could not allocate borrow summaries");
    }
}

rite settle_borrows() {
    vessel mut source_line = bootstrap_borrow_next();
    while source_line > 0 {
        vessel mut cursor = source_line - 1;
        vessel kind = required_line(&mut cursor);
        vessel parameters = heading(kind, cursor);
        vessel result = bootstrap_tissue(3);
        vessel _blocks = read_rite(parameters, result, &mut cursor);
        source_line = bootstrap_borrow_next();
    }
    if source_line < 0 {
        panic("MIR input: could not replay borrowed rite");
    }
}

rite emit_c() {
    if bootstrap_emit_begin() == 0 {
        panic("MIR C backend: requires supported signatures and an output file");
    }
    if bootstrap_replay_input() == 0 {
        panic("MIR input: could not replay stream for C emission");
    }
    vessel mut cursor = 0;
    header(&mut cursor);
    vessel mut kind = next_line(&mut cursor);
    while bootstrap_field_count() != 0 {
        vessel parameters = heading(kind, cursor);
        vessel symbol = natural(1, -1, cursor);
        vessel result = bootstrap_tissue(3);
        vessel exported = bootstrap_keyword(5) == C_EXPORT;
        vessel _name = required_line(&mut cursor);
        vessel entry = bootstrap_emit_entry_name();
        if bootstrap_capture_import_name() == 0 {
            panic("MIR line {}: could not save external symbol name", cursor);
        }
        vessel _locals = required_line(&mut cursor);
        vessel _local_count = load_slots(LOCALS_TABLE, cursor);
        vessel _temps = required_line(&mut cursor);
        vessel _temp_count = load_slots(TEMPS_TABLE, cursor);
        vessel _first_block = required_line(&mut cursor);
        kind = required_line(&mut cursor);
        if kind == EXTERN {
            if bootstrap_emit_import(symbol, parameters, result) == 0 {
                panic("MIR line {}: invalid or reserved external C symbol", cursor);
            }
            vessel _end = required_line(&mut cursor);
        } else {
            if bootstrap_emit_rite(symbol, parameters, result, entry) == 0 {
                panic("MIR line {}: C backend requires supported slots and a single parameterless main returning void, int, or Result", cursor);
            }
            vessel mut block = 0;
            while kind != END {
                bootstrap_emit_block(block);
                block = block + 1;
                while kind == AT {
                    if bootstrap_emit_instruction() == 0 {
                        panic("MIR line {}: unsupported C backend instruction", cursor);
                    }
                    kind = required_line(&mut cursor);
                }
                if bootstrap_emit_terminator(kind) == 0 {
                    panic("MIR line {}: unsupported C backend terminator", cursor);
                }
                kind = required_line(&mut cursor);
                if kind == BLOCK {
                    kind = required_line(&mut cursor);
                }
            }
            bootstrap_emit_end_rite();
            if exported && bootstrap_emit_export(symbol, parameters, result) == 0 {
                panic("MIR line {}: could not emit C export", cursor);
            }
        }
        kind = next_line(&mut cursor);
    }
    if bootstrap_emit_finish() == 0 {
        panic("MIR C backend: missing main or could not write output");
    }
}

rite main() {
    if bootstrap_prepare_input() == 0 {
        panic("MIR input: could not open replay buffer");
    }
    index_signatures();
    if bootstrap_replay_input() == 0 {
        panic("MIR input: could not replay stream");
    }
    vessel mut cursor = 0;
    header(&mut cursor);
    vessel mut kind = next_line(&mut cursor);
    vessel mut rites = 0;
    vessel mut blocks = 0;
    while bootstrap_field_count() != 0 {
        vessel parameters = heading(kind, cursor);
        vessel result = bootstrap_tissue(3);
        if result == LOCAL_RECORD || (result > STR && bootstrap_referent(result) != 0) {
            if bootstrap_borrow_begin(natural(1, -1, cursor), cursor) == 0 {
                panic("MIR line {}: could not track borrowed rite", cursor);
            }
        }
        blocks = blocks + read_rite(parameters, result, &mut cursor);
        rites = rites + 1;
        kind = next_line(&mut cursor);
    }
    settle_borrows();
    bootstrap_flow_close();
    if bootstrap_emit_requested() != 0 {
        emit_c();
        bootstrap_close_input();
        return;
    }
    bootstrap_close_input();
    io::println("MIR structure accepted");
    io::println(rites);
    io::println(blocks);
}
