surface Chapter {
    Heading("Ownership and borrowing", level: 1)
    Paragraph("Each value has one owner. The compiler frees the value when the owner goes away, so you need no garbage collector and no manual free.")

    Heading("Moves")
    Paragraph("Passing an owned value to a rite hands it over. `~str` is an owned text on the heap. After the call, `label` is empty and the compiler refuses to read it.")
    Link("moved.nc", href: "#refused-moved")

    Heading("Borrows")
    Paragraph("Lend a value with `&` and you keep it. `&Vec[int]` lets a rite read, and `&mut Vec[int]` lets it change the value. `*sample` reads the integer behind a reference.")
    Link("borrowed.nc", href: "#run-borrowed")

    Heading("One writer or many readers")
    Paragraph("While someone reads a value through a borrow, you cannot change it. Here `push` could move the numbers in memory while `view` points at them.")
    Link("conflict.nc", href: "#refused-conflict")
    Paragraph("Finish with the borrow first. Move the last use of `view` above the `push` and the program compiles.")

    Heading("Copies")
    Paragraph("The compiler copies numbers, `bool`, `char` and `str` when you assign them. A record moves unless you write `derive Copy` for it. Its fields must be copyable too.")
    Link("copy.nc", href: "#run-copy")

    Heading("Lifetimes")
    Paragraph("If a rite returns a reference, the caller has to know what it points into. The name `'a` ties the result to the parameters: use the result only as long as both specimens exist.")
    Link("lifetimes.nc", href: "#run-lifetimes")
}
