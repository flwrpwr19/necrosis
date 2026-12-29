// Owners, which are the values of `~` tissues.
//
// An owner is a block with a value in it that nothing else has, without a header of its own.
// What a collection has besides comes from the region of its owner. All of that goes away
// with the owner, and the references that the value has go with it.
//
// The owners are in a list, so that a check at the end of the program can see whether there
// are any left. Nothing drops those: the system takes the memory of the program back.

graft blocks;
graft counts;
graft lesions;
graft maps;
graft memory;
graft objects;
graft queues;
graft regions;
graft values;
graft vectors;

// The places in an owner: the owners before and after it in the list, or zero, its region of
// 16 bytes, the kind of its value, the bytes of its block, and the value.
fossil PREVIOUS: int = 0;
fossil NEXT: int = 8;
fossil REGION: int = 16;
fossil KIND: int = 32;
fossil SIZE: int = 40;
fossil VALUE: int = 48;

// The kind of a number, which has no references.
fossil PLAIN: int = 0;
fossil NUMBER_SIZE: int = 8;

// The most bytes of a text that has an owner around it.
fossil MOST_TEXT: int = 9223372036854775750;

// The start of the variable NECROSIS_DEBUG_LEAKS as numbers. The last two share bytes.
fossil NAME: int = 6001419578595558734;
fossil NAME_MIDDLE: int = 5503195701179663455;
fossil NAME_END: int = 4418958403088179015; // "G_LEAKS="
fossil NAME_SIZE: int = 21;

/* -------------------------------------------------------------------- list */

// An owner for a value of this size, whose bytes are still to be written.
rite new_owner(size: int, kind: int) -> int {
    vessel owner = blocks::necrosis_rt_block_take(VALUE + size);
    vessel state = memory::state();
    vessel next = memory::load(state, memory::OWNERS);
    memory::store(owner, PREVIOUS, 0);
    memory::store(owner, NEXT, next);
    regions::start(owner + REGION, regions::SMALL_PAGE);
    memory::store(owner, KIND, kind);
    memory::store(owner, SIZE, VALUE + size);
    if next != 0 {
        memory::store(next, PREVIOUS, owner);
    }
    memory::store(state, memory::OWNERS, owner);
    return owner;
}

/// Drop an owner with its value. The owner can be zero, which is none.
expose extern "C" rite necrosis_rt_drop_owned(owner: int) {
    if owner == 0 {
        return;
    }
    vessel previous = memory::load(owner, PREVIOUS);
    vessel next = memory::load(owner, NEXT);
    if previous == 0 {
        memory::store(memory::state(), memory::OWNERS, next);
    } else {
        memory::store(previous, NEXT, next);
    }
    if next != 0 {
        memory::store(next, PREVIOUS, previous);
    }
    // Numbers and texts have no references. The others need their memory for this.
    vessel kind = memory::load(owner, KIND);
    if kind >= values::RECORD_KIND {
        counts::necrosis_rt_release_inside(owner + VALUE, kind);
        regions::necrosis_rt_region_give(owner + REGION);
    }
    blocks::necrosis_rt_block_give(owner, memory::load(owner, SIZE));
}

/// Release what a rite still has when it ends. The slots have so many values with a count,
/// and then so many owners. Each of them can be zero.
expose extern "C" rite necrosis_rt_clean_up(slots: int, counted: int, owned: int) {
    vessel owners = slots + counted * 8;
    vessel mut slot = owners + owned * 8;
    while slot > owners {
        slot = slot - 8;
        necrosis_rt_drop_owned(memory::load(slot, 0));
    }
    slot = slots;
    while slot < owners {
        counts::necrosis_rt_release(memory::load(slot, 0));
        slot = slot + 8;
    }
}

// Whether the program is to say what it leaves behind.
rite tells_leaks() -> bool {
    vessel state = memory::state();
    vessel arguments = memory::load(state, memory::ARGUMENTS);
    if arguments == 0 {
        return false;
    }
    // The variables are after the arguments and a zero, and another zero ends them.
    vessel count = memory::signed(memory::load(state, memory::ARGUMENT_COUNT));
    vessel mut place = arguments + (count + 1) * 8;
    vessel mut variable = memory::load(place, 0);
    while variable != 0 {
        // Each part that is the same has no zero, so that the next eight bytes are there too.
        // The system has more than eight bytes after the start of the last variable.
        if memory::load(variable, 0) == NAME && memory::load(variable, 8) == NAME_MIDDLE && memory::load(variable, NAME_SIZE - 8) == NAME_END {
            return true;
        }
        place = place + 8;
        variable = memory::load(place, 0);
    }
    return false;
}

/// End the program with a lesion if there are owners.
expose extern "C" rite necrosis_rt_check_owners() {
    if memory::load(memory::state(), memory::OWNERS) != 0 && tells_leaks() {
        lesions::stop("lesion: native owners survived scope cleanup");
    }
}

/// End the program with a lesion if there are values with a count.
expose extern "C" rite necrosis_rt_check_live() {
    if blocks::live() != 0 && tells_leaks() {
        lesions::stop("lesion: native values survived program exit");
    }
}

/// The address of the value that an owner has.
expose extern "C" rite necrosis_rt_owner_payload(owner: int) -> int {
    return owner + VALUE;
}

/* ------------------------------------------------------- numbers and texts */

expose extern "C" rite necrosis_rt_own_bits(bits: int) -> int {
    vessel owner = new_owner(NUMBER_SIZE, PLAIN);
    memory::store(owner, VALUE, bits);
    return owner;
}

expose extern "C" rite necrosis_rt_read_owned_bits(owner: int) -> int {
    return memory::load(owner, VALUE);
}

expose extern "C" rite necrosis_rt_own_str(text: int) -> int {
    vessel length = memory::load(text, 0);
    if length < 0 || length > MOST_TEXT {
        lesions::necrosis_rt_memory_lesion(lesions::OWNED_TEXT_TOO_LARGE);
    }
    vessel owner = new_owner(length + objects::AROUND, values::TEXT_KIND);
    memory::memcpy(owner + VALUE, text, length + objects::AROUND);
    return owner;
}

expose extern "C" rite necrosis_rt_read_owned_str(owner: int) -> int {
    vessel length = memory::load(owner, VALUE);
    vessel text = objects::necrosis_rt_new_text(length);
    memory::memcpy(text, owner + VALUE, length + objects::AROUND);
    return text;
}

/* --------------------------------------------- records, options and results */

expose extern "C" rite necrosis_rt_own_record(record: int) -> int {
    vessel owner = new_owner(values::record_size(record), values::RECORD_KIND);
    values::copy_record(owner + VALUE, record);
    return owner;
}

expose extern "C" rite necrosis_rt_read_owned_record(owner: int) -> int {
    vessel record = blocks::necrosis_rt_object_new(values::record_size(owner + VALUE), values::RECORD_KIND);
    values::copy_record(record, owner + VALUE);
    return record;
}

/// An owned option always has its tag and what it holds, also if the option is that itself.
expose extern "C" rite necrosis_rt_own_option(option: int) -> int {
    vessel owner = new_owner(values::PAIR, values::OPTION_KIND);
    values::copy_option(owner + VALUE, option);
    return owner;
}

/// An option with an object of its own, whatever it holds.
expose extern "C" rite necrosis_rt_read_owned_option(owner: int) -> int {
    vessel option = blocks::necrosis_rt_object_new(values::PAIR, values::OPTION_KIND);
    values::copy_pair(option, owner + VALUE);
    return option;
}

expose extern "C" rite necrosis_rt_own_result(result: int) -> int {
    vessel owner = new_owner(values::PAIR, values::RESULT_KIND);
    values::copy_pair(owner + VALUE, result);
    return owner;
}

expose extern "C" rite necrosis_rt_read_owned_result(owner: int) -> int {
    vessel result = blocks::necrosis_rt_object_new(values::PAIR, values::RESULT_KIND);
    values::copy_pair(result, owner + VALUE);
    return result;
}

/* ------------------------------------------------------------- collections */

expose extern "C" rite necrosis_rt_new_owned_vector(tag: int) -> int {
    vessel owner = new_owner(vectors::SIZE, vectors::VECTOR_KIND);
    vectors::start(owner + VALUE, tag);
    return owner;
}

expose extern "C" rite necrosis_rt_own_vector(vector: int) -> int {
    vessel owner = new_owner(vectors::SIZE, vectors::VECTOR_KIND);
    vectors::copy(owner + VALUE, vector, owner + REGION);
    return owner;
}

expose extern "C" rite necrosis_rt_read_owned_vector(owner: int) -> int {
    vessel vector = blocks::necrosis_rt_object_new(vectors::SIZE, vectors::VECTOR_KIND);
    vectors::copy(vector, owner + VALUE, 0);
    return vector;
}

expose extern "C" rite necrosis_rt_owned_vector_push(owner: int, value: int) {
    vectors::push_in(owner + REGION, owner + VALUE, value);
}

expose extern "C" rite necrosis_rt_new_owned_map(key_tag: int, value_tag: int) -> int {
    vessel owner = new_owner(maps::SIZE, maps::MAP_KIND);
    maps::start(owner + VALUE, key_tag, value_tag, owner + REGION);
    return owner;
}

expose extern "C" rite necrosis_rt_own_map(map: int) -> int {
    vessel owner = new_owner(maps::SIZE, maps::MAP_KIND);
    maps::copy(owner + VALUE, map, owner + REGION);
    return owner;
}

expose extern "C" rite necrosis_rt_read_owned_map(owner: int) -> int {
    vessel map = blocks::necrosis_rt_object_new(maps::SIZE, maps::MAP_KIND);
    maps::copy(map, owner + VALUE, 0);
    return map;
}

expose extern "C" rite necrosis_rt_new_owned_queue(tag: int) -> int {
    vessel owner = new_owner(queues::SIZE, queues::QUEUE_KIND);
    queues::start(owner + VALUE, tag, owner + REGION);
    return owner;
}

expose extern "C" rite necrosis_rt_own_queue(queue: int) -> int {
    vessel owner = new_owner(queues::SIZE, queues::QUEUE_KIND);
    queues::copy(owner + VALUE, queue, owner + REGION);
    return owner;
}

expose extern "C" rite necrosis_rt_read_owned_queue(owner: int) -> int {
    vessel queue = blocks::necrosis_rt_object_new(queues::SIZE, queues::QUEUE_KIND);
    queues::copy(queue, owner + VALUE, 0);
    return queue;
}
