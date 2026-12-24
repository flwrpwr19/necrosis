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

/// The address of the runtime's own memory: 208 bytes that start as zeros.
expose extern "C" rite state() -> int;

/// The upper 64 bits of the product of two numbers without signs.
expose extern "C" rite high(left: int, right: int) -> int;

// The C library has these. The first one copies bytes to an address from another, and
// the second one finds a byte, or gives zero.
expose extern "C" rite memcpy(to: int, from: int, count: int) -> int;
expose extern "C" rite memchr(address: int, byte: int, count: int) -> int;
