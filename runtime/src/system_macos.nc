// What is different on each system, here for macOS. The others graft this tome as `system`.

graft memory;

/// The numbers of the errors that the runtime itself has to know.
expose fossil INTERRUPTED: int = 4;
expose fossil INPUT_OUTPUT: int = 5;
expose fossil NO_MEMORY: int = 12;
expose fossil INVALID: int = 22;
/// `EAGAIN` in C: a file that does not block has no place now.
expose fossil FULL: int = 35;
/// `EILSEQ` in C.
expose fossil NOT_TEXT: int = 92;
/// `EOVERFLOW` in C.
expose fossil TOO_LARGE: int = 84;

// The address of `errno` in C.
extern "C" rite __error() -> int;

/// The number of the last error in the C library.
expose rite error_number() -> int {
    return memory::load_four(__error(), 0);
}

// `write` and `poll` under names that C code cannot take. A function `write` in the C code
// of a program would else get what the runtime writes.
extern "C" rite __write_nocancel(file: int, address: int, count: int) -> int;
extern "C" rite __poll_nocancel(files: int, count: int, time: int) -> int;

/// Write bytes to a file. Gives how many it took, or less than zero after an error.
expose rite write(file: int, address: int, count: int) -> int {
    return __write_nocancel(file, address, count);
}

/// Wait for what these files are asked for, without an end if the time is less than zero.
expose rite poll(files: int, count: int, time: int) -> int {
    return memory::signed(__poll_nocancel(files, count, time));
}
