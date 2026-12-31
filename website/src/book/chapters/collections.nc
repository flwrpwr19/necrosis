surface Chapter {
    Heading("Collections", level: 1)
    Paragraph("Keep many values in a list, a map, a set or a queue from the standard library.")

    Heading("Vec")
    Paragraph("`Vec` is a list that grows. Indexes start at 0. `trays[9]` stops the program if there is no such place, and `trays.get(9)` gives you an `Option`.")
    Link("vectors.nc", href: "#run-vectors")
    Paragraph("`for tray in &trays` borrows the list, so you can use it after the loop. Write `*tray` for the value.")

    Heading("Map, Set and Queue")
    Paragraph("`Map` finds a value by its key. Inserting a key again replaces the value. `Set` keeps each value once, and `insert` tells you whether it was new. `Queue` hands values out in the order they came in.")
    Link("maps.nc", href: "#run-maps")
    Paragraph("A record, a `Vec`, a `Queue` and the values of a `Map` can hold collections too, as in `Vec[Vec[int]]`. Only `--backend own` builds them.")
    Paragraph("A `for` loop over a `Map` does not build yet. Keep the keys in a `Vec` if you need to walk over them.")
}
