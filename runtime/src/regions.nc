// Regions, which give all of their memory back at once.
//
// A region is 16 bytes: its first page, or zero, and the least size of a page. Memory comes
// from the first page, one part after the other. A new page goes before the others, and what
// is left of those stays unused.

graft blocks;
graft lesions;
graft memory;

// The places in a region.
fossil PAGES: int = 0;
fossil LEAST: int = 8;

// The places in a page: the next page, or zero, and how many of its bytes are used, of how
// many. These come after a header that keeps them at a multiple of 16.
fossil NEXT: int = 0;
fossil USED: int = 8;
fossil CAPACITY: int = 16;
fossil HEADER: int = 32;

fossil UNIT: int = 16;
/// The least size for a region with little memory: the largest page that is a small block.
expose fossil SMALL_PAGE: int = 224;
// The highest multiple of 16 that is still a number when a page has its header. A size above
// this, or below -15, is too large here. C asks the system for it and says that the
// allocation failed. No program can ask for such a size.
fossil MOST: int = 9223372036854775760;

/// Make a region that has no page yet.
expose rite start(region: int, least: int) {
    memory::store(region, PAGES, 0);
    memory::store(region, LEAST, least);
}

// This is a rite of its own so that a part of the first page keeps nothing on the stack.
rite take_page(region: int, bytes: int) -> int {
    vessel mut capacity = memory::load(region, LEAST);
    if bytes > capacity {
        capacity = bytes;
    }
    vessel page = blocks::necrosis_rt_block_take(HEADER + capacity);
    memory::store(page, NEXT, memory::load(region, PAGES));
    memory::store(page, USED, bytes);
    memory::store(page, CAPACITY, capacity);
    memory::store(region, PAGES, page);
    return page + HEADER;
}

rite refuse() -> int {
    lesions::necrosis_rt_memory_lesion(lesions::TOO_LARGE);
    return 0;
}

/// Memory at a multiple of 16, which stays until the region gives everything back.
expose extern "C" rite necrosis_rt_region_take(region: int, size: int) -> int {
    if size < 0 || size > MOST {
        return refuse();
    }
    vessel bytes = (size + UNIT - 1) / UNIT * UNIT;
    vessel page = memory::load(region, PAGES);
    if page != 0 {
        vessel used = memory::load(page, USED);
        // The sum of these could be too large for a number, but not what is left.
        if bytes <= memory::load(page, CAPACITY) - used {
            memory::store(page, USED, used + bytes);
            return page + HEADER + used;
        }
    }
    return take_page(region, bytes);
}

/// Give back all memory of a region, which is empty then and can be used again.
expose extern "C" rite necrosis_rt_region_give(region: int) {
    vessel mut page = memory::load(region, PAGES);
    memory::store(region, PAGES, 0);
    while page != 0 {
        vessel next = memory::load(page, NEXT);
        blocks::necrosis_rt_block_give(page, HEADER + memory::load(page, CAPACITY));
        page = next;
    }
}
