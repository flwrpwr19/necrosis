surface Chapter {
    Heading("Missing values and errors", level: 1)
    Paragraph("Necrosis has no null and no exceptions. A rite says in its type that it may have no answer or may fail.")

    Heading("Option")
    Paragraph("`Option[int]` is `Some(value)` or `None`. You reach the value through a `match`, so you deal with the empty case first.")
    Link("option.nc", href: "#run-option")

    Heading("Result")
    Paragraph("`Result[int, str]` is `Ok(value)` or `Err(message)`. Put `?` after a call to take the value out. If the call failed, `?` returns its error from your rite.")
    Link("result.nc", href: "#run-result")
    Paragraph("Use `str` for the error for now. The compiler accepts other error types, but it cannot build a `match` on them yet.")

    Heading("Errors from main")
    Paragraph("`main` can return `Result[void, str]`. On an error the program prints the message and ends with exit status 1.")
    Link("exit.nc", href: "#fails-exit")
    Paragraph("`main` can also return an `int`. The program ends with that number as its exit status.")

    Heading("Panic")
    Paragraph("`panic` stops the program. Use it for a mistake in the program itself, and use `Result` for what can go wrong outside it, such as a missing file.")
    Link("panic.nc", href: "#fails-panic")
}
