// What is different on each system, here for Linux. The others graft this tome as `system`.

graft memory;

/// The numbers of the errors that the runtime itself has to know.
expose fossil INTERRUPTED: int = 4;
expose fossil INPUT_OUTPUT: int = 5;
expose fossil NO_MEMORY: int = 12;
expose fossil INVALID: int = 22;
/// `EAGAIN` in C: a file that does not block has no place now.
expose fossil FULL: int = 11;
/// `EILSEQ` in C.
expose fossil NOT_TEXT: int = 84;

// The address of `errno` in C.
extern "C" rite __errno_location() -> int;

/// The number of the last error in the C library.
expose rite error_number() -> int {
    return memory::load_four(__errno_location(), 0);
}

/// Forget it, before a call that may end with an error and give none a number.
expose rite clear_error() {
    memory::store_four(__errno_location(), 0, 0);
}

// Functions of the system under names that C code cannot take. A function `write` in the C
// code of a program would else get what the runtime writes.
extern "C" rite __write(file: int, address: int, count: int) -> int;
extern "C" rite __poll(files: int, count: int, time: int) -> int;
extern "C" rite __read(file: int, address: int, count: int) -> int;
extern "C" rite __open(path: int, flags: int, mode: int) -> int;
extern "C" rite __close(file: int) -> int;
extern "C" rite __lseek(file: int, distance: int, from: int) -> int;

// `O_WRONLY`, `O_CREAT` and `O_TRUNC` in C.
fossil TO_WRITE: int = 577;
// Everybody may read and write a new file, but for what the user's mask takes away.
fossil MODE: int = 438;
// `SEEK_CUR` in C.
fossil FROM_HERE: int = 1;

/// Write bytes to a file. Gives how many it took, or less than zero after an error.
expose rite write(file: int, address: int, count: int) -> int {
    return __write(file, address, count);
}

/// Wait for what these files are asked for, without an end if the time is less than zero.
expose rite poll(files: int, count: int, time: int) -> int {
    return memory::signed(__poll(files, count, time));
}

/// Read bytes from a file. Gives how many there were, or less than zero after an error.
expose rite read(file: int, address: int, count: int) -> int {
    return __read(file, address, count);
}

/// Open a file to read it. Gives its number, or less than zero after an error. The path ends
/// with a zero.
expose rite open(path: int) -> int {
    return memory::signed(__open(path, 0, 0));
}

/// Make a file, or an empty one of one that is there, to write to. The same goes for the rest.
expose rite create(path: int) -> int {
    return memory::signed(__open(path, TO_WRITE, MODE));
}

/// Gives less than zero after an error.
expose rite close(file: int) -> int {
    return memory::signed(__close(file));
}

/// Go on this many bytes earlier in a file. Nothing happens if it is a pipe or a terminal.
expose rite go_back(file: int, count: int) {
    __lseek(file, -count, FROM_HERE);
}
