// What the program prints, the messages on standard error, and its end.
//
// The output waits in a buffer, whose places are in the runtime's own memory.

graft memory;
graft scalars;
graft system;

fossil BYTES: int = 8;
fossil NEWLINE: int = 10;
fossil MINUS: int = 45;
fossil DIGIT: int = 48;

/// The files that each program starts with.
fossil INPUT: int = 0;
fossil OUTPUT: int = 1;
fossil ERRORS: int = 2;

// How the output is written, which is zero before the first text.
/// When the buffer has no place for the next text, and at the end.
fossil WHOLE: int = 1;
/// After each end of a line too, for a terminal.
fossil LINES: int = 2;
/// Each text at once, as there is no memory for a buffer.
fossil DIRECT: int = 3;
/// By C's stream, with a buffer of `SHORT` bytes to make a line in.
fossil SHARED: int = 4;

/// The bytes of the buffer.
fossil SIZE: int = 65536;
/// The most bytes of a message, or of a line for C's stream, that is written at once.
fossil SHORT: int = 512;
// What asks `poll` whether a file has a place, after the four bytes of the file's number.
fossil HAS_PLACE: int = 17179869184;
/// The system refuses to write 2^31 bytes or more at once.
fossil MOST: int = 1073741824;

extern "C" rite isatty(file: int) -> int;
extern "C" rite fwrite(from: int, size: int, count: int, stream: int) -> int;
extern "C" rite exit(code: int);

/* ----------------------------------------------------------------- the buffer */

// Wait until a file that does not block has a place. False if there is no way to wait.
rite wait_for_place(file: int) -> bool {
    vessel asked = memory::state() + memory::SMALL;
    vessel mut found = -1;
    while found < 0 {
        memory::store(asked, 0, file + HAS_PLACE);
        found = system::poll(asked, 1, -1);
        if found < 0 && system::error_number() != system::INTERRUPTED {
            return false;
        }
    }
    return true;
}

// Whether to write again after this error.
rite goes_on(file: int, number: int) -> bool {
    if number == system::FULL {
        return wait_for_place(file);
    }
    return number == system::INTERRUPTED;
}

/// Write bytes to a file. Gives zero, or the number of the error that ended this, which is
/// never one that goes away. Nobody hears of an error of the output, as in C.
expose rite write_all(file: int, address: int, count: int) -> int {
    vessel mut at = address;
    vessel mut left = count;
    while left > 0 {
        vessel mut most = left;
        if most > MOST {
            most = MOST;
        }
        vessel written = system::write(file, at, most);
        if written > 0 {
            at = at + written;
            left = left - written;
        } else {
            vessel mut number = system::INPUT_OUTPUT;
            if written < 0 {
                number = system::error_number();
            }
            if !goes_on(file, number) {
                return number;
            }
        }
    }
    return 0;
}

// Find out how the output is written.
rite start(state: int) -> int {
    vessel mut mode = WHOLE;
    vessel buffer = memory::malloc(SIZE);
    if buffer == 0 {
        mode = DIRECT;
    } else if memory::signed(isatty(OUTPUT)) != 0 {
        mode = LINES;
    }
    memory::store(state, memory::OUT, buffer);
    memory::store(state, memory::OUT_MODE, mode);
    return mode;
}

// Print bytes after those in the buffer, and through it if they fit.
rite put_in_order(state: int, mode: int, address: int, count: int) {
    vessel mut used = memory::load(state, memory::OUT_USED);
    if used + count > SIZE {
        necrosis_rt_flush();
        used = 0;
    }
    if mode == DIRECT || count > SIZE {
        write_all(OUTPUT, address, count);
        return;
    }
    memory::memcpy(memory::load(state, memory::OUT) + used, address, count);
    memory::store(state, memory::OUT_USED, used + count);
}

// Print bytes that need more than a place in the buffer.
rite put_with_care(state: int, address: int, count: int) {
    vessel stream = memory::load(state, memory::STREAM);
    if stream != 0 {
        // C code may have given the variable another stream.
        fwrite(address, 1, count, memory::load(stream, 0));
        return;
    }
    vessel mut mode = memory::load(state, memory::OUT_MODE);
    if mode == 0 {
        mode = start(state);
    }
    vessel mut shown = 0;
    if mode == LINES {
        // What follows the last newline waits, as in C.
        shown = count;
        while shown > 0 && memory::load_byte(address, shown - 1) != NEWLINE {
            shown = shown - 1;
        }
        if shown > 0 {
            put_in_order(state, mode, address, shown);
            necrosis_rt_flush();
        }
    }
    put_in_order(state, mode, address + shown, count - shown);
}

/// Print these bytes.
expose rite put(address: int, count: int) {
    vessel state = memory::state();
    vessel used = memory::load(state, memory::OUT_USED);
    if memory::load(state, memory::OUT_MODE) != WHOLE || used + count > SIZE {
        put_with_care(state, address, count);
        return;
    }
    memory::memcpy(memory::load(state, memory::OUT) + used, address, count);
    memory::store(state, memory::OUT_USED, used + count);
}

/// Write what waits in the buffer.
expose extern "C" rite necrosis_rt_flush() {
    vessel state = memory::state();
    vessel used = memory::load(state, memory::OUT_USED);
    if used != 0 {
        memory::store(state, memory::OUT_USED, 0);
        write_all(OUTPUT, memory::load(state, memory::OUT), used);
    }
}

/// Write what waits in the buffer if a terminal shows it. The runtime calls this before it
/// reads input, so that a question is there before its answer.
expose rite show() {
    if memory::load(memory::state(), memory::OUT_MODE) == LINES {
        necrosis_rt_flush();
    }
}

/// Print through the C library from now on. A program with a part in C needs this before its
/// first output, as C may print too, and the order is that of the calls. The same goes for
/// what both read. These are the addresses of the variables that have C's streams.
///
/// C code can call a rite before `main` starts. So `main` and each rite that C can call do this
/// first, and nothing is in the buffers yet. Only the first call changes something.
extern "C" rite necrosis_rt_share_streams(written: int, read: int) {
    vessel state = memory::state();
    if memory::load(state, memory::STREAM) != 0 {
        return;
    }
    memory::store(state, memory::STREAM, written);
    memory::store(state, memory::IN, read);
    vessel buffer = memory::malloc(SHORT);
    if buffer != 0 {
        memory::store(state, memory::OUT, buffer);
        memory::store(state, memory::OUT_MODE, SHARED);
    }
}

/* ------------------------------------------------------------------- printing */

// A short text is made here, and then printed.
rite place() -> int {
    return memory::state() + memory::SCRATCH;
}

extern "C" rite necrosis_rt_print_int(value: int) {
    // The digits come from the end. The least number has no positive one.
    vessel end = place() + memory::SCRATCH_SIZE;
    memory::store_byte(end, -1, NEWLINE);
    vessel mut at = end - 1;
    vessel mut rest = value;
    if value > 0 {
        rest = -value;
    }
    while rest <= -10 {
        vessel next = rest / 10;
        at = at - 1;
        memory::store_byte(at, 0, DIGIT + next * 10 - rest);
        rest = next;
    }
    at = at - 1;
    memory::store_byte(at, 0, DIGIT - rest);
    if value < 0 {
        at = at - 1;
        memory::store_byte(at, 0, MINUS);
    }
    put(at, end - at);
}

extern "C" rite necrosis_rt_print_bool(value: int) {
    vessel at = place();
    // The first letter is in the lowest byte.
    if value != 0 {
        memory::store(at, 0, 44651868788); // "true" and a newline
        put(at, 5);
    } else {
        memory::store(at, 0, 11430844457318); // "false" and a newline
        put(at, 6);
    }
}

extern "C" rite necrosis_rt_print_char(value: int) {
    vessel at = place();
    vessel end = scalars::write(at, value);
    memory::store_byte(end, 0, NEWLINE);
    put(at, end + 1 - at);
}

extern "C" rite necrosis_rt_print(text: int) {
    put(text + BYTES, memory::load(text, 0));
}

extern "C" rite necrosis_rt_print_str(text: int) {
    vessel state = memory::state();
    vessel count = memory::load(text, 0);
    if memory::load(state, memory::OUT_MODE) == SHARED && count < SHORT {
        // Two calls of `fwrite` take much longer than a copy and one call.
        vessel line = memory::load(state, memory::OUT);
        memory::memcpy(line, text + BYTES, count);
        memory::store_byte(line, count, NEWLINE);
        put(line, count + 1);
        return;
    }
    put(text + BYTES, count);
    vessel at = place();
    memory::store_byte(at, 0, NEWLINE);
    put(at, 1);
}

/* --------------------------------------------------------- messages and the end */

/// Write bytes, a text and a newline on standard error, at once if they are few. This has to
/// work without memory, as it says so too.
expose rite complain(start: int, count: int, text: int) {
    vessel length = memory::load(text, 0);
    vessel all = count + length + 1;
    if all <= SHORT {
        vessel message = memory::malloc(SHORT);
        if message != 0 {
            memory::memcpy(message, start, count);
            memory::memcpy(message + count, text + BYTES, length);
            memory::store_byte(message, all - 1, NEWLINE);
            write_all(ERRORS, message, all);
            memory::free(message);
            return;
        }
    }
    write_all(ERRORS, start, count);
    write_all(ERRORS, text + BYTES, length);
    vessel at = place();
    memory::store_byte(at, 0, NEWLINE);
    write_all(ERRORS, at, 1);
}

extern "C" rite necrosis_rt_eprint_str(text: int) {
    complain(text, 0, text);
}

/// End the program, whose output is written first. As in C, what it has not used of its input
/// is there for the next program. C does that itself for its own stream, whose buffer we do not
/// have. A program that reads ends here too if `main` returns.
expose extern "C" rite necrosis_rt_exit(code: int) {
    necrosis_rt_flush();
    vessel state = memory::state();
    vessel unused = memory::load(state, memory::IN_END) - memory::load(state, memory::IN_FROM);
    if unused > 0 {
        system::go_back(INPUT, unused);
    }
    exit(code);
}
