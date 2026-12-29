// What is different on each system, here for macOS. The others graft this tome as `system`.

graft memory;

/// The numbers of the errors that the runtime itself has to know.
expose fossil INTERRUPTED: int = 4;
expose fossil INPUT_OUTPUT: int = 5;
expose fossil NO_MEMORY: int = 12;
expose fossil INVALID: int = 22;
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
