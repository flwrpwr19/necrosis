surface Chapter {
    Heading("Control flow", level: 1)
    Paragraph("Choose with if, and repeat with for and while.")

    Heading("Branches")
    Paragraph("A condition is a `bool` and needs no parentheses. An `if` with an `else` can also stand for a value. Its branches then end in the value, without a semicolon.")
    Link("branches.nc", href: "#run-branches")

    Heading("Loops")
    Paragraph("`for tray in 0..3` counts 0, 1, 2. The end is left out. `while` runs as long as its condition holds. `continue` starts the next round and `break` leaves the loop.")
    Link("loops.nc", href: "#run-loops")
    Paragraph("`for` also walks over a `Vec` and over your own iterators.")
    Link("Collections", href: "collections.html")
}
