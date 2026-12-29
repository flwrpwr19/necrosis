// Blocks of memory, and the headers of values.
//
// A small block has a multiple of 16 bytes, up to 256, and that multiple is its class.
// Its memory is part of a chunk, and it waits in the list of its class to be used again.
// Class zero is for the others, which come from the C library.

graft lesions;
graft memory;

// The places in the runtime's own memory. It starts with the first free block of each
// class. A free block has the address of the next one.
fossil CHUNK_NEXT: int = 136;
fossil CHUNK_LEFT: int = 144;
/// How many values there are.
expose fossil LIVE: int = 152;
// Every block comes from the C library if this is not zero.
fossil NO_CLASSES: int = 160;

expose fossil UNIT: int = 16;
/// The most bytes of a block that has a class.
expose fossil LARGEST: int = 256;
fossil CHUNK: int = 65536;

/// The bytes of a header, which is before its value.
expose fossil HEADER: int = 16;
/// The places of a header: a count of four bytes, a kind and a class of two bytes, and the
/// next of the values that wait for their release.
expose fossil KIND: int = 4;
expose fossil CLASS: int = 6;
expose fossil NEXT: int = 8;
// A header with a count of one is a sum with these.
fossil KINDS: int = 4294967296;
expose fossil CLASSES: int = 281474976710656;
// The highest number without the bytes of a header.
fossil MOST: int = 9223372036854775791;

rite from_library(size: int) -> int {
    vessel address = memory::malloc(size);
    if address == 0 {
        lesions::necrosis_rt_memory_lesion(lesions::FAILED);
    }
    return address;
}

rite class_of(size: int) -> int {
    if size > LARGEST || memory::load(memory::state(), NO_CLASSES) != 0 {
        return 0;
    }
    return (size + UNIT - 1) / UNIT;
}

rite take(class: int, size: int) -> int {
    if class == 0 {
        return from_library(size);
    }
    vessel state = memory::state();
    vessel list = state + class * 8;
    vessel block = memory::load(list, 0);
    if block != 0 {
        memory::store(list, 0, memory::load(block, 0));
        return block;
    }
    vessel bytes = class * UNIT;
    if memory::load(state, CHUNK_LEFT) < bytes {
        memory::store(state, CHUNK_NEXT, from_library(CHUNK));
        memory::store(state, CHUNK_LEFT, CHUNK);
    }
    vessel next = memory::load(state, CHUNK_NEXT);
    memory::store(state, CHUNK_NEXT, next + bytes);
    memory::store(state, CHUNK_LEFT, memory::load(state, CHUNK_LEFT) - bytes);
    return next;
}

/// Give back a block of this class.
expose rite give(address: int, class: int) {
    if class == 0 {
        memory::free(address);
        return;
    }
    vessel list = memory::state() + class * 8;
    memory::store(address, 0, memory::load(list, 0));
    memory::store(list, 0, address);
}

/// How many values there are.
expose rite live() -> int {
    return memory::load(memory::state(), LIVE);
}

/// A block without a header.
expose extern "C" rite necrosis_rt_block_take(size: int) -> int {
    if size < 0 {
        lesions::necrosis_rt_memory_lesion(lesions::TOO_LARGE);
    }
    return take(class_of(size), size);
}

/// Give back a block that had this size. Its address can be zero.
expose extern "C" rite necrosis_rt_block_give(address: int, size: int) {
    if address != 0 {
        give(address, class_of(size));
    }
}

/// A block of `new` bytes that starts with the `old` bytes of another, which is given back.
/// The address of that one can be zero, and it is never the larger one.
expose extern "C" rite necrosis_rt_block_resize(address: int, old: int, new: int) -> int {
    // The C library can often extend a large block where it is. For a new size of zero it
    // may give no block, and a negative one is a lesion of its own.
    if address != 0 && new > 0 && class_of(old) == 0 && class_of(new) == 0 {
        vessel resized = memory::realloc(address, new);
        if resized == 0 {
            lesions::necrosis_rt_memory_lesion(lesions::FAILED);
        }
        return resized;
    }
    vessel resized = necrosis_rt_block_take(new);
    if address != 0 {
        memory::memcpy(resized, address, old);
        necrosis_rt_block_give(address, old);
    }
    return resized;
}

// A new value, when no block that waits is right for it.
rite object_from_chunk(size: int, kind: int) -> int {
    if size < 0 || size > MOST {
        lesions::necrosis_rt_memory_lesion(lesions::TOO_LARGE);
    }
    vessel bytes = size + HEADER;
    vessel class = class_of(bytes);
    vessel header = take(class, bytes);
    memory::store(header, 0, 1 + kind * KINDS + class * CLASSES);
    return header + HEADER;
}

/// A value with one reference, whose bytes are still to be written.
expose extern "C" rite necrosis_rt_object_new(size: int, kind: int) -> int {
    vessel state = memory::state();
    memory::store(state, LIVE, memory::load(state, LIVE) + 1);
    // Most values take a block that waits, and need no other rite. When every block comes
    // from the C library, none waits.
    vessel bytes = size + HEADER;
    if bytes <= LARGEST {
        if bytes >= HEADER {
            vessel class = (bytes + UNIT - 1) / UNIT;
            vessel list = state + class * 8;
            vessel header = memory::load(list, 0);
            if header != 0 {
                memory::store(list, 0, memory::load(header, 0));
                memory::store(header, 0, 1 + kind * KINDS + class * CLASSES);
                return header + HEADER;
            }
        }
    }
    return object_from_chunk(size, kind);
}

/// A value of a block from the C library, which has a place for the header before the bytes.
/// The block belongs to the value now, or it goes away.
expose rite object_from_block(block: int, size: int, kind: int) -> int {
    vessel bytes = size + HEADER;
    if class_of(bytes) != 0 {
        vessel object = necrosis_rt_object_new(size, kind);
        memory::memcpy(object, block + HEADER, size);
        memory::free(block);
        return object;
    }
    // The block may have more bytes than it needs. If it cannot get smaller, it stays.
    vessel mut header = memory::realloc(block, bytes);
    if header == 0 {
        header = block;
    }
    vessel state = memory::state();
    memory::store(state, LIVE, memory::load(state, LIVE) + 1);
    memory::store(header, 0, 1 + kind * KINDS);
    return header + HEADER;
}
