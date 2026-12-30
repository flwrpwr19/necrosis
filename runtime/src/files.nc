// Files, the input, and the arguments of the program.
//
// What is read is only used if it is valid UTF-8, as texts always are. A path needs no copy,
// because a text has a zero after its bytes already.
//
// Nothing here has a text of its own, as a new one takes memory. Messages are numbers.

graft blocks;
graft counts;
graft lesions;
graft memory;
graft objects;
graft output;
graft scalars;
graft system;
graft texts;
graft values;
graft vectors;

// The bytes of a text start after its length.
fossil BYTES: int = 8;
fossil NEWLINE: int = 10;
fossil INPUT: int = 0;

/// The bytes of the input's buffer, and of the memory that a file is first read into.
fossil SIZE: int = 65536;
// Where the bytes start in the block of `read_rest`: after a header and their number.
fossil BLOCK_START: int = 24;
/// The memory for a line that the buffer does not have as a whole.
fossil LINE: int = 256;
/// The system refuses to read 2^31 bytes or more at once.
fossil MOST: int = 1073741824;
/// More bytes than any text has, for the search of the zero at its end.
fossil ENDLESS: int = 4611686018427387904;
/// Where the input's buffer starts and ends once the input has ended.
fossil ENDED: int = -1;
fossil MOST_BYTE: int = 255;

// " is not valid UTF-8" as numbers, of which the last two share bytes.
fossil IS_NOT: int = 2338616625293650208; // " is not "
fossil IS_VALID: int = 6076798887843881334; // "valid UT"
fossil IS_UTF8: int = 4047968968095327337; // "id UTF-8"
fossil INVALID_SIZE: int = 19;
fossil FILE: int = 1701603686; // "file"
fossil FILE_SIZE: int = 4;
fossil STANDARD: int = 7237954635114312819; // "standard"
fossil STANDARD_INPUT: int = 8391737100187231346; // "rd input"
fossil STANDARD_INPUT_SIZE: int = 14;
// "byte " and " is outside 0 to 255".
fossil BYTE: int = 139141085538;
fossil BYTE_SIZE: int = 5;
fossil OUTSIDE: int = 8319403531806402848; // " is outs"
fossil OUTSIDE_FROM: int = 8031079426582471785; // "ide 0 to"
fossil OUTSIDE_TO: int = 892678688; // " 255"
fossil OUTSIDE_SIZE: int = 20;

extern "C" rite strerror(number: int) -> int;
// C's input stream, which only a program with a part in C has.
extern "C" rite getchar() -> int;
extern "C" rite fread(to: int, size: int, count: int, stream: int) -> int;
extern "C" rite ferror(stream: int) -> int;
extern "C" rite clearerr(stream: int);

/* -------------------------------------------------------------------- results */

rite text_of(address: int, count: int) -> int {
    vessel text = objects::necrosis_rt_new_text(count);
    memory::memcpy(text + BYTES, address, count);
    return text;
}

// The text of C for an error of the system.
rite error(number: int) -> int {
    vessel address = strerror(number);
    vessel end = memory::memchr(address, 0, ENDLESS);
    return values::necrosis_rt_result_err(text_of(address, end - address));
}

// That what this names is not valid UTF-8.
rite not_text(is_file: bool) -> int {
    vessel mut size = STANDARD_INPUT_SIZE;
    if is_file {
        size = FILE_SIZE;
    }
    vessel text = objects::necrosis_rt_new_text(size + INVALID_SIZE);
    if is_file {
        memory::store_four(text, BYTES, FILE);
    } else {
        memory::store(text, BYTES, STANDARD);
        memory::store(text, BYTES + STANDARD_INPUT_SIZE - 8, STANDARD_INPUT);
    }
    vessel at = text + BYTES + size;
    memory::store(at, 0, IS_NOT);
    memory::store(at, 8, IS_VALID);
    memory::store(at, INVALID_SIZE - 8, IS_UTF8);
    return values::necrosis_rt_result_err(text);
}

rite not_a_byte(value: int) -> int {
    vessel digits = texts::necrosis_rt_display_int(value);
    vessel count = memory::load(digits, 0);
    vessel text = objects::necrosis_rt_new_text(BYTE_SIZE + count + OUTSIDE_SIZE);
    memory::store(text, BYTES, BYTE);
    memory::memcpy(text + BYTES + BYTE_SIZE, digits + BYTES, count);
    vessel at = text + BYTES + BYTE_SIZE + count;
    memory::store(at, 0, OUTSIDE);
    memory::store(at, 8, OUTSIDE_FROM);
    memory::store_four(at, 16, OUTSIDE_TO);
    counts::necrosis_rt_release(digits);
    return values::necrosis_rt_result_err(text);
}

/* -------------------------------------------------------------------- reading */

// Every number below zero that a rite here gives is that of an error with a minus before it.

// Read some bytes. Gives how many there are, or zero at the end.
rite read_some(file: int, address: int, count: int) -> int {
    vessel mut most = count;
    if most > MOST {
        most = MOST;
    }
    if file == INPUT {
        output::show();
    }
    while true {
        vessel found = system::read(file, address, most);
        if found >= 0 {
            return found;
        }
        vessel number = system::error_number();
        if number != system::INTERRUPTED {
            return -number;
        }
    }
    return 0;
}

// The number of an error in C's stream. There is none if the stream has it from earlier.
rite stream_error() -> int {
    vessel number = system::error_number();
    if number == 0 {
        return system::INPUT_OUTPUT;
    }
    return number;
}

// Read some bytes of C's input stream, with the same result. As in C, an error from earlier
// counts once the stream has fewer bytes than asked for.
rite read_shared(stream: int, address: int, count: int) -> int {
    while true {
        system::clear_error();
        vessel found = fread(address, 1, count, stream);
        if found == count || memory::signed(ferror(stream)) == 0 {
            return found;
        }
        vessel number = stream_error();
        if number != system::INTERRUPTED {
            return -number;
        }
        clearerr(stream);
        if found > 0 {
            return found;
        }
    }
    return 0;
}

// Other memory of this size with the same bytes. Without any, the first is given back too.
rite resized(block: int, size: int) -> int {
    vessel larger = memory::realloc(block, size);
    if larger == 0 {
        memory::free(block);
    }
    return larger;
}

// All that is left, after `kept` bytes at an address that belong before it. `stream` is that
// of C, or zero to read from the file. Gives a block with a place for the header of a value,
// the number of bytes, and then them, with a place for one more.
rite read_rest(file: int, stream: int, from: int, kept: int) -> int {
    vessel mut capacity = SIZE;
    vessel mut length = kept;
    vessel mut block = memory::malloc(BLOCK_START + capacity + 1);
    if block == 0 {
        return -system::NO_MEMORY;
    }
    if kept > 0 {
        memory::memcpy(block + BLOCK_START, from, kept);
    }
    vessel mut found = 1;
    while found > 0 {
        if length == capacity {
            capacity = capacity * 2;
            block = resized(block, BLOCK_START + capacity + 1);
            if block == 0 {
                return -system::NO_MEMORY;
            }
        }
        if stream != 0 {
            found = read_shared(stream, block + BLOCK_START + length, capacity - length);
        } else {
            found = read_some(file, block + BLOCK_START + length, capacity - length);
        }
        if found > 0 {
            length = length + found;
        }
    }
    if found < 0 {
        memory::free(block);
        return found;
    }
    memory::store(block, blocks::HEADER, length);
    return block;
}

// The result for what `read_rest` gives, whose block goes away or is the text.
rite text_result(block: int, is_file: bool) -> int {
    if block < 0 {
        return error(-block);
    }
    vessel count = memory::load(block, blocks::HEADER);
    if !scalars::is_utf8(block + BLOCK_START, count) {
        memory::free(block);
        return not_text(is_file);
    }
    return values::necrosis_rt_result_ok_str(objects::text_from_block(block, count));
}

/* ------------------------------------------------------------------ the input */

rite line_result(address: int, count: int) -> int {
    if !scalars::is_utf8(address, count) {
        return error(system::NOT_TEXT);
    }
    return values::necrosis_rt_result_ok_str(text_of(address, count));
}

// Read into the buffer, which has nothing left. Gives how many bytes there are.
rite fill(state: int) -> int {
    // As in C, the input has only one end, also if there is more later.
    if memory::load(state, memory::IN_FROM) == ENDED {
        return 0;
    }
    vessel mut buffer = memory::load(state, memory::IN);
    if buffer == 0 {
        buffer = memory::malloc(SIZE);
        if buffer == 0 {
            return -system::NO_MEMORY;
        }
        memory::store(state, memory::IN, buffer);
    }
    vessel found = read_some(INPUT, buffer, SIZE);
    if found == 0 {
        end_input(state);
    } else if found > 0 {
        memory::store(state, memory::IN_FROM, buffer);
        memory::store(state, memory::IN_END, buffer + found);
    }
    return found;
}

rite end_input(state: int) {
    memory::store(state, memory::IN_FROM, ENDED);
    memory::store(state, memory::IN_END, ENDED);
}

// Read a line that the buffer does not have as a whole.
rite read_long_line(state: int) -> int {
    vessel mut block = 0;
    vessel mut capacity = 0;
    vessel mut length = 0;
    vessel mut is_whole = false;
    while !is_whole {
        vessel mut from = memory::load(state, memory::IN_FROM);
        vessel mut count = memory::load(state, memory::IN_END) - from;
        if count == 0 {
            count = fill(state);
            if count < 0 {
                memory::free(block);
                return error(-count);
            }
            if count == 0 {
                is_whole = true;
            }
            from = memory::load(state, memory::IN_FROM);
        }
        if count > 0 {
            vessel newline = memory::memchr(from, NEWLINE, count);
            if newline != 0 {
                count = newline + 1 - from;
                is_whole = true;
            }
            memory::store(state, memory::IN_FROM, from + count);
            if is_whole && length == 0 {
                return line_result(from, count);
            }
            if length + count > capacity {
                capacity = (length + count) * 2;
                block = resized(block, capacity);
                if block == 0 {
                    return error(system::NO_MEMORY);
                }
            }
            memory::memcpy(block + length, from, count);
            length = length + count;
        }
    }
    vessel result = line_result(block, length);
    memory::free(block);
    return result;
}

// Read a line from C's stream, so that C code can go on after it.
rite read_shared_line(stream: int) -> int {
    vessel mut capacity = LINE;
    vessel mut length = 0;
    vessel mut block = memory::malloc(capacity);
    vessel mut byte = 0;
    while block != 0 && byte != NEWLINE {
        byte = memory::signed(getchar());
        if byte >= 0 {
            if length == capacity {
                capacity = capacity * 2;
                block = resized(block, capacity);
            }
            if block != 0 {
                memory::store_byte(block, length, byte);
                length = length + 1;
            }
        } else if memory::signed(ferror(stream)) == 0 {
            byte = NEWLINE;
        } else {
            vessel number = stream_error();
            if number != system::INTERRUPTED {
                memory::free(block);
                return error(number);
            }
            clearerr(stream);
        }
    }
    if block == 0 {
        return error(system::NO_MEMORY);
    }
    vessel result = line_result(block, length);
    memory::free(block);
    return result;
}

extern "C" rite necrosis_rt_read_line() -> int {
    vessel state = memory::state();
    vessel from = memory::load(state, memory::IN_FROM);
    vessel count = memory::load(state, memory::IN_END) - from;
    if count > 0 {
        vessel newline = memory::memchr(from, NEWLINE, count);
        if newline != 0 {
            memory::store(state, memory::IN_FROM, newline + 1);
            return line_result(from, newline + 1 - from);
        }
    }
    if memory::load(state, memory::STREAM) != 0 {
        return read_shared_line(memory::load(memory::load(state, memory::IN), 0));
    }
    return read_long_line(state);
}

extern "C" rite necrosis_rt_read_all() -> int {
    vessel state = memory::state();
    if memory::load(state, memory::STREAM) != 0 {
        vessel stream = memory::load(memory::load(state, memory::IN), 0);
        return text_result(read_rest(INPUT, stream, 0, 0), false);
    }
    vessel from = memory::load(state, memory::IN_FROM);
    if from == ENDED {
        return line_result(0, 0);
    }
    vessel kept = memory::load(state, memory::IN_END) - from;
    end_input(state);
    vessel block = read_rest(INPUT, 0, from, kept);
    if block < 0 {
        // The input has not ended, but what was read of it is gone.
        memory::store(state, memory::IN_FROM, 0);
        memory::store(state, memory::IN_END, 0);
    }
    return text_result(block, false);
}

/* ------------------------------------------------------------------ the files */

// Whether no file can have this path, as it would end at a zero inside.
rite is_cut(path: int) -> bool {
    return memory::memchr(path + BYTES, 0, memory::load(path, 0)) != 0;
}

// Read a whole file. Gives the same as `read_rest`.
rite read_file(path: int) -> int {
    if is_cut(path) {
        return -system::INVALID;
    }
    vessel file = system::open(path + BYTES);
    if file < 0 {
        return -system::error_number();
    }
    vessel block = read_rest(file, 0, 0, 0);
    system::close(file);
    return block;
}

// Write a file from its start.
rite write_file(path: int, address: int, count: int) -> int {
    if is_cut(path) {
        return error(system::INVALID);
    }
    vessel file = system::create(path + BYTES);
    if file < 0 {
        return error(system::error_number());
    }
    vessel mut number = output::write_all(file, address, count);
    if system::close(file) < 0 && number == 0 {
        number = system::error_number();
    }
    if number != 0 {
        return error(number);
    }
    return values::necrosis_rt_result_ok(0);
}

extern "C" rite necrosis_rt_read_to_string(path: int) -> int {
    return text_result(read_file(path), true);
}

extern "C" rite necrosis_rt_write(path: int, text: int) -> int {
    return write_file(path, text + BYTES, memory::load(text, 0));
}

/// Append a number for each byte of the file, or leave the vector as it was.
extern "C" rite necrosis_rt_read_bytes(path: int, vector: int) -> int {
    vessel block = read_file(path);
    if block < 0 {
        return error(-block);
    }
    vessel count = memory::load(block, blocks::HEADER);
    vessel mut to = vectors::extend(vector, count);
    for from in block + BLOCK_START..block + BLOCK_START + count {
        memory::store(to, 0, memory::load_byte(from, 0));
        to = to + 8;
    }
    memory::free(block);
    return values::necrosis_rt_result_ok(0);
}

/// Each number is one byte, and all are checked before the file changes.
extern "C" rite necrosis_rt_write_bytes(path: int, vector: int) -> int {
    vessel count = memory::load(vector, vectors::LENGTH);
    vessel mut from = memory::load(vector, vectors::VALUES);
    vessel block = blocks::necrosis_rt_block_take(count + 1);
    for at in block..block + count {
        vessel value = memory::load(from, 0);
        if value < 0 || value > MOST_BYTE {
            blocks::necrosis_rt_block_give(block, count + 1);
            return not_a_byte(value);
        }
        memory::store_byte(at, 0, value);
        from = from + 8;
    }
    vessel result = write_file(path, block, count);
    blocks::necrosis_rt_block_give(block, count + 1);
    return result;
}

/* -------------------------------------------------------- the start and the end */

/// Keep what the system gives the program. The first number is an `int` of C.
extern "C" rite necrosis_rt_set_args(count: int, arguments: int) {
    vessel state = memory::state();
    memory::store(state, memory::ARGUMENT_COUNT, count);
    memory::store(state, memory::ARGUMENTS, arguments);
}

/// The arguments after the program's own name.
extern "C" rite necrosis_rt_args() -> int {
    vessel state = memory::state();
    vessel found = vectors::necrosis_rt_vec_new(values::TEXT);
    vessel arguments = memory::load(state, memory::ARGUMENTS);
    for i in 1..memory::signed(memory::load(state, memory::ARGUMENT_COUNT)) {
        vessel address = memory::load(arguments, i * 8);
        vessel count = memory::memchr(address, 0, ENDLESS) - address;
        if !scalars::is_utf8(address, count) {
            lesions::stop("lesion: command-line argument is not valid UTF-8");
        }
        vectors::necrosis_rt_str_vec_push(found, text_of(address, count));
    }
    return found;
}

/// The exit code for what `main` gives, whose error ends the program.
extern "C" rite necrosis_rt_result_status(result: int) -> int {
    if values::necrosis_rt_result_is_ok(result) == 0 {
        lesions::necrosis_rt_panic(values::necrosis_rt_result_error(result));
    }
    return 0;
}
