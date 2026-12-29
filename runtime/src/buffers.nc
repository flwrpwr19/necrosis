// The memory of a collection besides its value.
//
// A collection that an owner has takes its memory from the region of the owner, which gives
// everything back at once, when the owner goes away.

graft blocks;
graft counts;
graft memory;
graft regions;

/// Memory from a region, or a block if the region is zero.
expose rite take(region: int, size: int) -> int {
    if region != 0 {
        return regions::necrosis_rt_region_take(region, size);
    }
    return blocks::necrosis_rt_block_take(size);
}

/// Give back what `take` gave for the same region and size. The address can be zero.
expose rite give(region: int, address: int, size: int) {
    if region == 0 {
        blocks::necrosis_rt_block_give(address, size);
    }
}

/// Copy values with this tag, each of which gets a reference more.
expose rite copy_values(to: int, from: int, count: int, tag: int) {
    memory::memcpy(to, from, count * 8);
    if counts::is_counted(tag) {
        vessel mut at = to;
        vessel end = to + count * 8;
        while at < end {
            counts::necrosis_rt_retain(memory::load(at, 0));
            at = at + 8;
        }
    }
}
