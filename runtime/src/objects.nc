// What the texts need from the part of the runtime that is still in C.
//
// Every value here is the address of an object, whose header is before it. A new object
// comes with a reference, and what goes into another object gives its reference away.

/// A text of this length, whose bytes are still to be written.
expose extern "C" rite necrosis_rt_new_text(length: int) -> int;
