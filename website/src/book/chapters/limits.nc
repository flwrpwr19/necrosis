surface Chapter {
    Heading("What does not build yet", level: 1)
    Paragraph("Necrosis is young. The specification describes more than the compiler can build. These are the gaps that you may meet first, with a way around each.")

    Heading("Ranges with an end")
    Paragraph("Write `1..4` for 1, 2, 3.")
    Link("inclusive.nc", href: "#refused-inclusive")

    Heading("Arrays")
    Paragraph("An array has no length and no loop yet. Use a `Vec`.")
    Link("array.nc", href: "#refused-array")

    Heading("Error types of your own")
    Paragraph("Use `str` for the error.")
    Link("fault.nc", href: "#refused-fault")

    Heading("A list of records in a Result")
    Paragraph("Lend the rite a `&mut Vec` to fill, and return `Result[void, str]`. The specimen program does this.")
    Link("list.nc", href: "#refused-list")

    Heading("Loops over a map")
    Paragraph("Keep the keys in a `Vec` beside the map.")
    Link("pairs.nc", href: "#refused-pairs")

    Heading("More gaps")
    List {
        Text("A rite without a name works as an event handler only. Elsewhere, pass the name of a rite.")
        Text("Rites in an `impl` block need `self`. Write a plain rite to construct a value.")
        Text("There is no `+=`. Write `count = count + 1`.")
        Text("A type parameter takes one bound.")
        Text("Programs with a native window do not build. `necrosis preview --native` shows a part of the widgets.")
        Text("A web event handler writes `int` pulses only, and it cannot use `vessel mut` or `for`. Use `while` and count in a pulse.")
    }
    Paragraph("Our build compiles the five samples on this page and stops when one of them starts to work.")
    Link("Read the specification", href: "../specification.html")
    Link("See the roadmap", href: "../roadmap.html")
}
