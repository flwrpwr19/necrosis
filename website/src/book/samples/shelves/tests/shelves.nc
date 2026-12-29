graft store::shelf;
graft store::shelf::Shelf;

culture empty_shelf_is_free {
    vessel empty = Shelf { number: 1, jars: 0 };
    assert_eq(shelf::free(&empty), shelf::CAPACITY);
}
