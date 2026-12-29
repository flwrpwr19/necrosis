surface Chapter {
    Heading("Pattern matching", level: 1)
    Paragraph("Compare a value with several patterns, and take out its parts in the same step.")

    Heading("Arms")
    Paragraph("Each arm of a `match` has a pattern, `=>`, and an expression or a block. A comma follows each arm, also after a block. The first pattern that fits wins, and `_` fits anything.")
    Link("patterns.nc", href: "#run-patterns")
    Paragraph("A pattern can hold a number, a text, a variant, a tuple, or a record with some of its fields fixed. A plain name in a pattern takes the value it meets.")

    Heading("The compiler checks for gaps")
    Paragraph("A `match` has to cover each case. Leave one out and the compiler tells you which. If you add a variant later, this check finds the places that need a new arm.")
    Link("missing-arm.nc", href: "#refused-missing-arm")
}
