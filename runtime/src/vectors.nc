// Vectors.
//
// A vector has the number of its values, how many its memory has room for, the address of
// that memory, and the tag of them all. What goes into a vector gives its reference away.

graft blocks;
graft buffers;
graft counts;
graft lesions;
graft memory;
graft regions;
graft values;

/// The kind of a vector.
expose fossil VECTOR_KIND: int = 5;

/// The places in a vector.
expose fossil LENGTH: int = 0;
fossil CAPACITY: int = 8;
expose fossil VALUES: int = 16;
fossil TAG: int = 24;
/// The bytes of a vector.
expose fossil SIZE: int = 32;

fossil FIRST_CAPACITY: int = 4;
// Twice as many values are more bytes than a number without a sign can count.
fossil MOST: int = 1152921504606846975;

expose extern "C" rite necrosis_rt_vec_new(tag: int) -> int {
    vessel vector = blocks::necrosis_rt_object_new(SIZE, VECTOR_KIND);
    start(vector, tag);
    return vector;
}

/// Make these bytes a vector without values.
expose rite start(vector: int, tag: int) {
    memory::store(vector, LENGTH, 0);
    memory::store(vector, CAPACITY, 0);
    memory::store(vector, VALUES, 0);
    memory::store(vector, TAG, tag);
}

/// Make these bytes a vector with the same values as another. Its memory comes from the
/// region, or is a block if that is zero.
expose rite copy(to: int, from: int, region: int) {
    start(to, memory::load(from, TAG));
    vessel length = memory::load(from, LENGTH);
    if length != 0 {
        vessel values = buffers::take(region, length * 8);
        memory::store(to, LENGTH, length);
        memory::store(to, CAPACITY, length);
        memory::store(to, VALUES, values);
        buffers::copy_values(values, memory::load(from, VALUES), length, memory::load(from, TAG));
    }
}

// The room of a vector that is full and grows.
rite next_capacity(capacity: int) -> int {
    if capacity > MOST {
        lesions::necrosis_rt_memory_lesion(lesions::VECTOR_TOO_LARGE);
    }
    if capacity == 0 {
        return FIRST_CAPACITY;
    }
    return capacity * 2;
}

/// Put a value at the end of a vector whose memory comes from this region.
expose rite push_in(region: int, vector: int, value: int) {
    vessel length = memory::load(vector, LENGTH);
    if length == memory::load(vector, CAPACITY) {
        vessel next = next_capacity(length);
        vessel values = regions::necrosis_rt_region_take(region, next * 8);
        if length != 0 {
            memory::memcpy(values, memory::load(vector, VALUES), length * 8);
        }
        memory::store(vector, VALUES, values);
        memory::store(vector, CAPACITY, next);
    }
    memory::store(memory::load(vector, VALUES), length * 8, value);
    memory::store(vector, LENGTH, length + 1);
}

// This is a rite of its own so that most pushes keep nothing on the stack.
rite grow_and_push(vector: int, value: int) {
    vessel capacity = memory::load(vector, CAPACITY);
    vessel next = next_capacity(capacity);
    vessel previous = memory::load(vector, VALUES);
    vessel mut address = 0;
    if capacity * 8 > blocks::LARGEST {
        address = blocks::necrosis_rt_block_resize(previous, capacity * 8, next * 8);
    } else {
        // A small block always moves, and these steps are fewer than those of a resize.
        address = blocks::necrosis_rt_block_take(next * 8);
        if capacity != 0 {
            memory::memcpy(address, previous, capacity * 8);
            blocks::necrosis_rt_block_give(previous, capacity * 8);
        }
    }
    memory::store(vector, VALUES, address);
    memory::store(vector, CAPACITY, next);
    memory::store(address, capacity * 8, value);
    memory::store(vector, LENGTH, capacity + 1);
}

expose extern "C" rite necrosis_rt_vec_push_bits(vector: int, value: int) {
    vessel length = memory::load(vector, LENGTH);
    if length == memory::load(vector, CAPACITY) {
        grow_and_push(vector, value);
        return;
    }
    memory::store(memory::load(vector, VALUES), length * 8, value);
    memory::store(vector, LENGTH, length + 1);
}

expose extern "C" rite necrosis_rt_vec_push(vector: int, value: int) {
    necrosis_rt_vec_push_bits(vector, value);
}

expose extern "C" rite necrosis_rt_str_vec_push(vector: int, text: int) {
    necrosis_rt_vec_push_bits(vector, text);
}

expose extern "C" rite necrosis_rt_vec_len(vector: int) -> int {
    return memory::load(vector, LENGTH);
}

/// Make a vector longer by so many values. Gives the address of the first, and all of them
/// are still to be written.
expose rite extend(vector: int, count: int) -> int {
    vessel length = memory::load(vector, LENGTH);
    vessel capacity = memory::load(vector, CAPACITY);
    vessel total = length + count;
    if total > capacity {
        vessel resized = blocks::necrosis_rt_block_resize(memory::load(vector, VALUES), capacity * 8, total * 8);
        memory::store(vector, VALUES, resized);
        memory::store(vector, CAPACITY, total);
    }
    memory::store(vector, LENGTH, total);
    return memory::load(vector, VALUES) + length * 8;
}

// End the program, as the last step of a rite that then needs nothing on the stack.
rite refuse_index() -> int {
    lesions::necrosis_rt_memory_lesion(lesions::INDEX_OUT_OF_BOUNDS);
    return 0;
}

// Here and in `necrosis_rt_vec_set`, one `if` in another takes fewer steps than `&&`.
expose extern "C" rite necrosis_rt_vec_index_bits(vector: int, index: int) -> int {
    if index >= 0 {
        if index < memory::load(vector, LENGTH) {
            return memory::load(memory::load(vector, VALUES), index * 8);
        }
    }
    return refuse_index();
}

expose extern "C" rite necrosis_rt_vec_index(vector: int, index: int) -> int {
    return necrosis_rt_vec_index_bits(vector, index);
}

expose extern "C" rite necrosis_rt_str_vec_index(vector: int, index: int) -> int {
    return necrosis_rt_vec_index_bits(vector, index);
}

/// Put a value in the place of another, whose reference goes away after that.
expose extern "C" rite necrosis_rt_vec_set(vector: int, index: int, value: int) {
    if index >= 0 {
        if index < memory::load(vector, LENGTH) {
            vessel place = memory::load(vector, VALUES) + index * 8;
            vessel previous = memory::load(place, 0);
            memory::store(place, 0, value);
            // Numbers have tags from zero to two. They need no call, and no jump here.
            vessel tag = memory::load(vector, TAG);
            if tag <= 2 {
                if tag >= 0 {
                    return;
                }
            }
            counts::necrosis_rt_release_tagged(tag, previous);
            return;
        }
    }
    lesions::necrosis_rt_memory_lesion(lesions::INDEX_OUT_OF_BOUNDS);
}

/// Whether there is a value at an index. It is then at the address `bits`, without an option.
expose extern "C" rite necrosis_rt_vec_find(vector: int, index: int, bits: int) -> int {
    if index >= 0 && index < memory::load(vector, LENGTH) {
        memory::store(bits, 0, memory::load(memory::load(vector, VALUES), index * 8));
        return 1;
    }
    return 0;
}

/// An option with the value at an index, or none.
expose extern "C" rite necrosis_rt_vec_get_tagged(vector: int, index: int, tag: int) -> int {
    if index >= 0 && index < memory::load(vector, LENGTH) {
        return values::option_copy(tag, memory::load(memory::load(vector, VALUES), index * 8));
    }
    return values::necrosis_rt_option_none();
}

expose extern "C" rite necrosis_rt_vec_get(vector: int, index: int) -> int {
    return necrosis_rt_vec_get_tagged(vector, index, values::INT);
}

expose extern "C" rite necrosis_rt_str_vec_get(vector: int, index: int) -> int {
    return necrosis_rt_vec_get_tagged(vector, index, values::TEXT);
}

/// Take the last value out, if there is one, and store it at the address `bits`.
expose extern "C" rite necrosis_rt_vec_take(vector: int, bits: int) -> int {
    vessel length = memory::load(vector, LENGTH);
    if length == 0 {
        return 0;
    }
    memory::store(vector, LENGTH, length - 1);
    memory::store(bits, 0, memory::load(memory::load(vector, VALUES), length * 8 - 8));
    return 1;
}

/// Take the last value out. Its reference goes to the option.
expose extern "C" rite necrosis_rt_vec_pop_tagged(vector: int, tag: int) -> int {
    vessel length = memory::load(vector, LENGTH);
    if length == 0 {
        return values::necrosis_rt_option_none();
    }
    memory::store(vector, LENGTH, length - 1);
    return values::necrosis_rt_option_wrap(tag, memory::load(memory::load(vector, VALUES), length * 8 - 8));
}

expose extern "C" rite necrosis_rt_vec_pop(vector: int) -> int {
    return necrosis_rt_vec_pop_tagged(vector, values::INT);
}

expose extern "C" rite necrosis_rt_str_vec_pop(vector: int) -> int {
    return necrosis_rt_vec_pop_tagged(vector, values::TEXT);
}
