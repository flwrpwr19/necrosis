/// The number of jars that one shelf holds.
expose fossil CAPACITY: int = 12;

/// One shelf and the jars on it.
expose tissue Shelf {
    number: int,
    jars: int,
}

/// Counts the places left on a shelf.
expose rite free(shelf: &Shelf) -> int {
    return at_least_zero(CAPACITY - shelf.jars);
}

rite at_least_zero(n: int) -> int {
    if n < 0 {
        return 0;
    }
    return n;
}

culture overfull_shelf_has_no_room {
    vessel shelf = Shelf { number: 1, jars: 20 };
    assert_eq(free(&shelf), 0);
}
