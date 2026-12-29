surface Chapter {
    Heading("A whole program", level: 1)
    Paragraph("This program reads a log of weighed specimens and prints the total for each organ. It has three tomes, a test file and proper error messages.")

    Heading("The input")
    Link("intake.txt", href: "#file-specimens/intake.txt")

    Heading("One line")
    Paragraph("The tome `record` turns a line into a record. It says what is wrong with a line that it cannot read. Its cultures check both outcomes.")
    Link("src/record.nc", href: "#file-specimens/src/record.nc")

    Heading("The whole log")
    Paragraph("The tome `ledger` reads all lines and adds up the weights. The map remembers the place of each organ in the list.")
    Link("src/ledger.nc", href: "#file-specimens/src/ledger.nc")
    Paragraph("`read` fills a list that the caller lends to it. A `Result` cannot carry a `Vec` of records yet.")

    Heading("The entry")
    Paragraph("`main` takes the file name, and `?` passes each error on.")
    Link("src/main.nc", href: "#file-specimens/src/main.nc")

    Heading("A test from outside")
    Link("tests/intake.nc", href: "#file-specimens/tests/intake.nc")

    Heading("Run it")
    Paragraph("The folder also holds a damaged log, to try the error message.")
    Link("damaged.txt", href: "#file-specimens/damaged.txt")
    Link("Necrosis.toml", href: "#file-specimens/Necrosis.toml")
    Link("Terminal", href: "#session-specimens")
    Paragraph("`necrosis build --release` writes the finished program to `target/release/specimens`. Things to try next: sort the totals, print the average weight, or accept more than one file.")
}
