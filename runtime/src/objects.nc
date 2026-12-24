// What the texts need from the part of the runtime that is still in C.
//
// Every value here is the address of an object, whose header is before it. A new object
// comes with a reference, and what goes into another object gives its reference away.

/// The kinds of what an option or a vector has.
expose fossil INT: int = 1;
expose fossil TEXT: int = 3;

/// The places of a vector: how many values there are, and the address of the first.
expose fossil COUNT: int = 0;
expose fossil VALUES: int = 16;

/// Add a reference.
expose extern "C" rite necrosis_rt_retain(value: int);

expose extern "C" rite necrosis_rt_option_none() -> int;
expose extern "C" rite necrosis_rt_option_wrap(kind: int, value: int) -> int;

expose extern "C" rite necrosis_rt_vec_new(kind: int) -> int;
expose extern "C" rite necrosis_rt_str_vec_push(vector: int, text: int);

/// A text of this length, whose bytes are still to be written.
expose extern "C" rite necrosis_rt_new_text(length: int) -> int;
