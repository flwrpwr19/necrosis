surface Chapter {
    Heading("Grafts and generics", level: 1)
    Paragraph("Write code once for many types, and say what those types must be able to do.")

    Heading("Grafts")
    Paragraph("A `graft` with a body lists methods. `impl Weighed for Bone` supplies them for one type. `describe[T: Weighed]` then takes any type with that graft.")
    Link("grafts.nc", href: "#run-grafts")

    Heading("Generic types")
    Paragraph("Square brackets hold type parameters. The compiler works out `T` at each use. `Copy` allows copies of a value, and `Ord` allows `<` and `>`.")
    Link("generics.nc", href: "#run-generics")
    Paragraph("A parameter takes one bound. You cannot ask for `Copy` and `Ord` together yet.")

    Heading("Iterators")
    Paragraph("Implement `Iterator` and a `for` loop can walk over your type. `next` returns `Some(item)` until it runs out. `iter::map` and `iter::filter` use up an iterator and collect the results in a `Vec`.")
    Link("iterators.nc", href: "#run-iterators")
}
