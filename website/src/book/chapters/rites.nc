surface Chapter {
    Heading("Rites", level: 1)
    Paragraph("Write functions with typed parameters, return values from them, and pass them to each other.")

    Heading("Parameters and results")
    Paragraph("Write the type of each parameter, and the type of the result after `->`. Leave the arrow out if the rite returns nothing. A rite can call itself or a rite further down in the file.")
    Link("rites.nc", href: "#run-rites")
    Paragraph("Use `return` to give a value back. The last line of a rite is not an implicit result.")

    Heading("Rites as values")
    Paragraph("The type `fn(int) -> int` stands for a rite from an integer to an integer. Pass the name of a rite where you need one.")
    Link("callbacks.nc", href: "#run-callbacks")
    Paragraph("You can write a rite without a name in one place: the event handler of a surface. The chapter on state shows it.")
    Link("State and events", href: "state.html")
}
