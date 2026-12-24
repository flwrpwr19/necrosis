// The memory of a collection besides its value.
//
// A collection that an owner has takes its memory from the region of the owner, which is
// still in C. The region gives everything back at once, when the owner goes away.

graft blocks;

// Memory from a region, whose address is not zero.
extern "C" rite necrosis_rt_region_take(region: int, size: int) -> int;

/// Memory from a region, or a block if the region is zero.
expose rite take(region: int, size: int) -> int {
    if region != 0 {
        return necrosis_rt_region_take(region, size);
    }
    return blocks::necrosis_rt_block_take(size);
}

/// Give back what `take` gave for the same region and size. The address can be zero.
expose rite give(region: int, address: int, size: int) {
    if region == 0 {
        blocks::necrosis_rt_block_give(address, size);
    }
}
