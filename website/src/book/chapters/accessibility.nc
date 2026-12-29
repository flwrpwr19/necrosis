surface Chapter {
    Heading("Accessibility", level: 1)
    Paragraph("The built-in widgets work with a keyboard and a screen reader. A checker finds common mistakes in what you add.")

    Heading("Ask for an autopsy")
    Paragraph("`necrosis autopsy` reads the source and warns about it. This surface has four problems.")
    Link("unclear.nc", href: "#lint-unclear")
    List {
        Text("`W8001`: the text has too little contrast with its background.")
        Text("`W8002`: an `Input` has no label.")
        Text("`W8003`: a plain length equals a token. Use the token.")
        Text("`W8004`: a button is smaller than 44 by 44 pixels, which is hard to hit with a finger.")
    }

    Heading("Stop a build on warnings")
    Paragraph("With `--strict`, a warning counts as an error and the command ends with exit status 1. Use it on your build server.")
    Link("Terminal", href: "#session-strict")
    Paragraph("Our build runs `necrosis autopsy --strict` on each surface that this book shows in a box.")
    Link("Terminal", href: "#session-clean-lint")

    Heading("Check these yourself")
    List {
        Text("Go through the page with the Tab key. Can you reach and see each control?")
        Text("Give the page one `Heading` with `level: 1`, and do not skip levels below it.")
        Text("Say in words what a color says. Do not rely on red alone.")
        Text("Write link texts that make sense on their own.")
    }
}
