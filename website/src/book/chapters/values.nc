surface Chapter {
    Heading("Values and types", level: 1)
    Paragraph("Name values with vessels and fossils, and let the compiler check their types.")

    Heading("Vessels")
    Paragraph("`vessel` names a value. Write the type after a colon, or leave it out when the value shows it. Only a `vessel mut` can change.")
    Link("values.nc", href: "#run-values")
    Paragraph("A `fossil` is a constant. It stands outside the rites and needs a type.")

    Heading("Types")
    List {
        Text("`int` is a signed 64-bit integer.")
        Text("`float` is a 64-bit floating-point number.")
        Text("`bool` is `true` or `false`.")
        Text("`char` is one Unicode character, in single quotes.")
        Text("`str` is text in UTF-8, in double quotes.")
        Text("`(int, str)` is a tuple. Take it apart with a pattern, as `vessel (row, column)` does above.")
        Text("`void` is the result of a rite that returns nothing.")
    }

    Heading("Values that stay the same")
    Paragraph("The compiler refuses to change a vessel without `mut`. It names the error, called a lesion, with a code.")
    Link("unset.nc", href: "#refused-unset")

    Heading("Text and numbers")
    Paragraph("`++` joins two texts. `fmt::format` puts a value in the place of each `{{}}`. Dividing two integers drops the remainder, and `%` gives it to you.")
    Link("format.nc", href: "#run-format")

    Heading("Operators")
    List {
        Text("Arithmetic: `+` `-` `*` `/` `%`")
        Text("Comparison: `==` `!=` `<` `<=` `>` `>=`")
        Text("Logic: `&&` `||` `!`")
        Text("Bits of an `int`: `&` `|` `^` `<<` `>>`")
    }
    Paragraph("A debug build stops the program when an integer grows past 64 bits. A build with `--release` wraps around. Dividing an integer by zero stops both.")
}
