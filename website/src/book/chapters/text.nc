surface Chapter {
    Heading("Text, files and input", level: 1)
    Paragraph("Take text apart, turn it into numbers, and read it from files, arguments and the keyboard.")

    Heading("Text")
    Paragraph("`split` returns a `Vec[str]`. `parse` returns an `Option[int]`, because not every text is a number.")
    Link("text.nc", href: "#run-text")
    Paragraph("`len` and `slice` count bytes in UTF-8, so `née` has length 4. `slice` returns `None` for a range that ends outside the text or cuts a character in two.")

    Heading("Files and arguments")
    Paragraph("`env::args()` holds the arguments, without the name of the program. The rites that read and write files return a `Result`.")
    Link("files.nc", href: "#file-files.nc")
    Paragraph("With `necrosis run`, put the arguments after `--`.")
    Link("Terminal", href: "#session-files")

    Heading("Standard input")
    Paragraph("`read_line` returns one line with its line ending, or an empty text at the end of the input. `read_all` returns the rest. `eprintln` writes to standard error.")
    Link("input.nc", href: "#file-input.nc")
    Link("Terminal", href: "#session-input")
}
