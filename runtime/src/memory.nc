// Memory, as the runtime sees it. An address is a number.
//
// `necrosis native --runtime` makes one instruction of each call here. The addresses do
// not have to be multiples of eight, and nothing checks them.

/// Eight bytes at a distance from an address.
expose extern "C" rite load(address: int, distance: int) -> int;
expose extern "C" rite store(address: int, distance: int, value: int);

/// One byte, as a number from 0 to 255.
expose extern "C" rite load_byte(address: int, distance: int) -> int;
/// Store the lowest byte of a number.
expose extern "C" rite store_byte(address: int, distance: int, value: int);

/// Four bytes, as a number with a sign.
expose extern "C" rite load_four(address: int, distance: int) -> int;
/// Store the lowest four bytes of a number.
expose extern "C" rite store_four(address: int, distance: int, value: int);

/// The address of the runtime's own memory: 320 bytes that start as zeros.
expose extern "C" rite state() -> int;

/// The upper 64 bits of the product of two numbers without signs.
expose extern "C" rite high(left: int, right: int) -> int;

// The places in the runtime's own memory that are not those of `blocks` and `values`.
/// The block in which floats become texts, or zero before the first one.
expose fossil FLOATS: int = 168;
/// The buffer of the output, how many bytes of it are used, and how the output is written.
expose fossil OUT: int = 208;
expose fossil OUT_USED: int = 216;
expose fossil OUT_MODE: int = 224;
/// The buffer of the input, and where the bytes that are still to be read start and end. If
/// the program has a part in C, the first is the address of the variable with C's input stream.
expose fossil IN: int = 232;
expose fossil IN_FROM: int = 240;
expose fossil IN_END: int = 248;
/// The arguments of the program.
expose fossil ARGUMENT_COUNT: int = 256;
expose fossil ARGUMENTS: int = 264;
/// The first of the owners.
expose fossil OWNERS: int = 272;
/// The address of the variable with C's output stream if the program has a part in C, or zero.
/// A program reads it itself when C calls a rite, so the compiler has this place too.
expose fossil STREAM: int = 280;
/// For a number of four bytes that gets its sign.
expose fossil SMALL: int = 288;
/// The last bytes are for a short text that is about to be printed.
expose fossil SCRATCH: int = 296;
expose fossil SCRATCH_SIZE: int = 24;

/// An `int` of C as a number. Only the lowest four bytes of such a result are certain.
expose rite signed(value: int) -> int {
    vessel state = state();
    store_four(state, SMALL, value);
    return load_four(state, SMALL);
}

// The C library has these. The first two give zero if there is no memory.
expose extern "C" rite malloc(size: int) -> int;
expose extern "C" rite realloc(address: int, size: int) -> int;
expose extern "C" rite free(address: int);
// The first one copies bytes to an address from another, and the second one finds a byte,
// or gives zero.
expose extern "C" rite memcpy(to: int, from: int, count: int) -> int;
expose extern "C" rite memchr(address: int, byte: int, count: int) -> int;
