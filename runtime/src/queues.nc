// Queues.
//
// A queue has the place of its first value, the number of its values, how many its memory
// has room for, the address of that memory, the tag of them all, and the region of its
// owner, or zero. The values go on at the start of the memory after its end. What goes
// into a queue gives its reference away.

graft blocks;
graft buffers;
graft lesions;
graft memory;
graft values;

/// The kind of a queue.
expose fossil QUEUE_KIND: int = 7;

// The places in a queue.
fossil HEAD: int = 0;
fossil LENGTH: int = 8;
fossil CAPACITY: int = 16;
fossil VALUES: int = 24;
fossil TAG: int = 32;
fossil REGION: int = 40;
/// The bytes of a queue.
expose fossil SIZE: int = 48;

fossil FIRST_CAPACITY: int = 4;
// Twice as many values are more bytes than a number without a sign can count.
fossil MOST: int = 1152921504606846975;

expose extern "C" rite necrosis_rt_queue_new(tag: int) -> int {
    vessel queue = blocks::necrosis_rt_object_new(SIZE, QUEUE_KIND);
    start(queue, tag, 0);
    return queue;
}

/// Make these bytes a queue without values. The region is zero for a queue without an owner.
expose rite start(queue: int, tag: int, region: int) {
    memory::store(queue, HEAD, 0);
    memory::store(queue, LENGTH, 0);
    memory::store(queue, CAPACITY, 0);
    memory::store(queue, VALUES, 0);
    memory::store(queue, TAG, tag);
    memory::store(queue, REGION, region);
}

/// Make these bytes a queue with the same values as another, of which the first one is at
/// the start of the memory. The region is zero for a queue without an owner.
expose rite copy(to: int, from: int, region: int) {
    vessel tag = memory::load(from, TAG);
    vessel length = memory::load(from, LENGTH);
    vessel capacity = memory::load(from, CAPACITY);
    start(to, tag, region);
    if capacity == 0 {
        return;
    }
    vessel values = buffers::take(region, capacity * 8);
    memory::store(to, LENGTH, length);
    memory::store(to, CAPACITY, capacity);
    memory::store(to, VALUES, values);
    // The values after the end of the memory, if there are any, are at its start.
    vessel previous = memory::load(from, VALUES);
    vessel head = memory::load(from, HEAD);
    vessel mut before = capacity - head;
    if before > length {
        before = length;
    }
    buffers::copy_values(values, previous + head * 8, before, tag);
    buffers::copy_values(values + before * 8, previous, length - before, tag);
}

// Move the values of a full queue to memory with more room, where the first one is at the
// start. This is a rite of its own so that most pushes keep nothing on the stack.
rite grow_and_push(queue: int, value: int) {
    vessel capacity = memory::load(queue, CAPACITY);
    if capacity > MOST {
        lesions::necrosis_rt_memory_lesion(lesions::QUEUE_TOO_LARGE);
    }
    vessel mut next = FIRST_CAPACITY;
    if capacity != 0 {
        next = capacity * 2;
    }
    vessel region = memory::load(queue, REGION);
    vessel previous = memory::load(queue, VALUES);
    vessel address = buffers::take(region, next * 8);
    if capacity != 0 {
        vessel before = memory::load(queue, HEAD) * 8;
        vessel after = capacity * 8 - before;
        memory::memcpy(address, previous + before, after);
        memory::memcpy(address + after, previous, before);
        buffers::give(region, previous, capacity * 8);
    }
    memory::store(address, capacity * 8, value);
    memory::store(queue, HEAD, 0);
    memory::store(queue, LENGTH, capacity + 1);
    memory::store(queue, CAPACITY, next);
    memory::store(queue, VALUES, address);
}

expose extern "C" rite necrosis_rt_queue_push(queue: int, value: int) {
    vessel length = memory::load(queue, LENGTH);
    vessel capacity = memory::load(queue, CAPACITY);
    if length == capacity {
        grow_and_push(queue, value);
        return;
    }
    vessel mut place = memory::load(queue, HEAD) + length;
    if place >= capacity {
        place = place - capacity;
    }
    memory::store(memory::load(queue, VALUES) + place * 8, 0, value);
    memory::store(queue, LENGTH, length + 1);
}

// Take the first value out. The queue has one.
rite take_first(queue: int) -> int {
    vessel head = memory::load(queue, HEAD);
    vessel mut next = head + 1;
    if next == memory::load(queue, CAPACITY) {
        next = 0;
    }
    memory::store(queue, HEAD, next);
    memory::store(queue, LENGTH, memory::load(queue, LENGTH) - 1);
    return memory::load(memory::load(queue, VALUES) + head * 8, 0);
}

/// Take the first value out, if there is one, and store it at the address `bits`.
expose extern "C" rite necrosis_rt_queue_take(queue: int, bits: int) -> int {
    if memory::load(queue, LENGTH) == 0 {
        return 0;
    }
    memory::store(bits, 0, take_first(queue));
    return 1;
}

/// Take the first value out. Its reference goes to the option.
expose extern "C" rite necrosis_rt_queue_pop_tagged(queue: int, tag: int) -> int {
    if memory::load(queue, LENGTH) == 0 {
        return values::necrosis_rt_option_none();
    }
    return values::necrosis_rt_option_wrap(tag, take_first(queue));
}

expose extern "C" rite necrosis_rt_queue_pop(queue: int) -> int {
    return necrosis_rt_queue_pop_tagged(queue, values::INT);
}

/// Whether there is a first value. It is then at the address `bits`, without an option.
expose extern "C" rite necrosis_rt_queue_first(queue: int, bits: int) -> int {
    if memory::load(queue, LENGTH) == 0 {
        return 0;
    }
    memory::store(bits, 0, memory::load(memory::load(queue, VALUES) + memory::load(queue, HEAD) * 8, 0));
    return 1;
}

/// An option with the first value, or none.
expose extern "C" rite necrosis_rt_queue_peek_tagged(queue: int, tag: int) -> int {
    if memory::load(queue, LENGTH) == 0 {
        return values::necrosis_rt_option_none();
    }
    return values::option_copy(tag, memory::load(memory::load(queue, VALUES) + memory::load(queue, HEAD) * 8, 0));
}

expose extern "C" rite necrosis_rt_queue_peek(queue: int) -> int {
    return necrosis_rt_queue_peek_tagged(queue, values::INT);
}

expose extern "C" rite necrosis_rt_queue_len(queue: int) -> int {
    return memory::load(queue, LENGTH);
}
