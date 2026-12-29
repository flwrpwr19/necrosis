surface Chapter {
    Heading("Cultures", level: 1)
    Paragraph("Write tests next to the code they check, and run them with one command.")

    Heading("Write a culture")
    Paragraph("A `culture` has a name and a body. `assert_eq` compares two values and stops the culture if they differ. The second culture here has a wrong number in it on purpose.")
    Link("cultures.nc", href: "#file-cultures.nc")
    Link("Terminal", href: "#session-cultures")
    Paragraph("`necrosis test` ends with exit status 1 if a culture fails, so a build server can stop there. Builds leave cultures out of the program.")

    Heading("Where cultures go")
    Paragraph("A culture in a tome can use the private rites of that tome. A culture in `tests/` sees only what the project exposes. Call `panic` in a culture to fail it with your own message.")
    Paragraph("The commands chapter lists the options: fixture files, timings and JUnit reports.")
    Link("Test options", href: "commands.html#test")
}
