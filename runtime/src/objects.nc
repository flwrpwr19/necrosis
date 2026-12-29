// New texts.
//
// A text has its length, its bytes, and a zero that a program in C can end it by. It is the
// address of an object, whose header is before it, and comes with a reference.

graft blocks;
graft lesions;
graft memory;
graft values;

/// The bytes of a text besides its own: its length before them, and the zero after them.
expose fossil AROUND: int = 9;
fossil BYTES: int = 8;

// The longest text whose block has a class: `blocks::LARGEST` without the header and `AROUND`.
fossil LONGEST: int = 231;
// The header of a text with one reference, without its class: 1 for the reference, and
// `values::TEXT_KIND`, which is 1 as well, times 2^32, where the kind starts.
fossil NEW: int = 4294967297;
// What makes a length the bytes of its block, rounded up to whole units by the division. This
// is `blocks::HEADER + AROUND + blocks::UNIT - 1`.
fossil ROUND_UP: int = 40;

// A new text, when no block waits for it.
rite text_from_chunk(length: int) -> int {
    if length < 0 {
        lesions::necrosis_rt_memory_lesion(lesions::TEXT_TOO_LARGE);
    }
    vessel text = blocks::necrosis_rt_object_new(length + AROUND, values::TEXT_KIND);
    memory::store(text, 0, length);
    memory::store_byte(text + length, BYTES, 0);
    return text;
}

/// A text of this length, whose bytes are still to be written.
expose extern "C" rite necrosis_rt_new_text(length: int) -> int {
    // Programs make texts all the time, so this takes a block that waits by itself, as
    // `necrosis_rt_object_new` does, and keeps nothing on the stack for a call.
    if length <= LONGEST {
        if length >= 0 {
            vessel class = (length + ROUND_UP) / blocks::UNIT;
            vessel state = memory::state();
            vessel list = state + class * 8;
            vessel header = memory::load(list, 0);
            if header != 0 {
                memory::store(list, 0, memory::load(header, 0));
                memory::store(state, blocks::LIVE, memory::load(state, blocks::LIVE) + 1);
                memory::store(header, 0, NEW + class * blocks::CLASSES);
                vessel text = header + blocks::HEADER;
                memory::store(text, 0, length);
                memory::store_byte(text + length, BYTES, 0);
                return text;
            }
        }
    }
    return text_from_chunk(length);
}

/// A text of a block from the C library, which has a place for the header, one for the length,
/// and the bytes. The block belongs to the text now, or it goes away.
expose rite text_from_block(block: int, length: int) -> int {
    vessel text = blocks::object_from_block(block, length + AROUND, values::TEXT_KIND);
    memory::store(text, 0, length);
    memory::store_byte(text + length, BYTES, 0);
    return text;
}
