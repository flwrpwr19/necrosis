surface Chapter {
    Heading("Install and first program", level: 1)
    Paragraph("Build the necrosis command from source, then create a project and run it.")

    Heading("Build the toolchain")
    Paragraph("You need Rust 1.75 or newer, a C compiler and Git. Necrosis runs on macOS with an ARM64 processor and on Linux x64. There are no release downloads yet, so you build the command yourself.")
    Link("Terminal", href: "#commands-install")
    Paragraph("The `export` line lasts until you close the terminal. Add the folder to `PATH` in your shell profile to keep it.")

    Heading("Create a project")
    Paragraph("`necrosis new` writes a project with one program and one web page.")
    Link("Terminal", href: "#session-new")
    List {
        Text("`Necrosis.toml` holds the name, the version and the dependencies.")
        Text("`src/main.nc` holds the program. It starts at `main`.")
        Text("`web/main.nc` holds the page that `necrosis preview` opens.")
        Text("`tests/` takes the cultures, which is the Necrosis word for tests.")
        Text("`assets/` starts empty.")
    }

    Heading("Read a program")
    Paragraph("A source file ends in `.nc`. You can run one file without a project, and most samples in this book are single files. Copy a sample, save it under the name above it, and run it.")
    Link("rites.nc", href: "#run-rites")
    Paragraph("A `rite` is a function. `graft std::io;` imports the tome, or module, that prints. Statements end in a semicolon.")

    Heading("Words to know")
    Paragraph("Necrosis has its own names for familiar things.")
    List {
        Text("`rite`: a function")
        Text("`vessel`: a local variable")
        Text("`fossil`: a constant")
        Text("`tissue`: a type, either a record or a set of variants")
        Text("`graft`: an import, or an interface that types implement")
        Text("`tome`: a source file seen as a module")
        Text("`expose`: public")
        Text("`culture`: a test")
        Text("`lesion`: an error")
        Text("`surface`: a part of a user interface")
        Text("`pulse`: a value that surfaces watch")
    }

    Heading("Set up an editor")
    Paragraph("`necrosis lsp` is a language server. Point your editor's LSP client at it for `.nc` files. It shows errors as you type, completes names, jumps to definitions, renames and formats.")
}
