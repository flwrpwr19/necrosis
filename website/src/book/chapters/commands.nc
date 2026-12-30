surface Chapter {
    Heading("Commands", level: 1)
    Paragraph("What the necrosis command can do. Most commands take a file or a folder, and use the current folder without one.")

    Paragraph("`necrosis help` lists the commands, and `necrosis build --help` explains one of them. Some have a second name in the language of the trade, such as `biopsy` for `check` and `culture` for `test`.")

    Heading("New")
    Paragraph("`necrosis new` makes a project in a new or empty folder. The other name is `genesis`.")
    Link("Terminal", href: "#session-new")

    Heading("Check")
    Paragraph("`necrosis check` looks for errors in syntax, names, types and ownership, and builds nothing.")
    Link("Terminal", href: "#commands-check")
    Paragraph("It may add a note that the check is incomplete. Then the file contains something that the checker does not cover yet. `build` and `run` insist on a complete check of what they compile.")

    Heading("Build")
    Paragraph("`necrosis build` writes a program to `target/debug`, or to `target/release` with `--release`. `--web` writes a page to `target/web`, and `--wasm` a module to `target/wasm`.")
    Paragraph("Three backends can make the program.")
    Link("Terminal", href: "#commands-backends")
    List {
        Text("Cranelift is the default. It needs a C compiler, such as Clang or GCC, to link the program.")
        Text("LLVM needs a C compiler too, and Clang 15 or newer. `NECROSIS_CLANG` names another Clang.")
        Text("`own` is the compiler that is written in Necrosis. It builds for the computer it runs on. On macOS it needs no C compiler, unless the project has C sources. On Linux a C compiler links the program.")
    }
    Paragraph("`necrosis` looks for the program `necrosis-own` in its own folder. Without it, build that compiler and say where it is. Run these lines in the source folder of the toolchain.")
    Link("Terminal", href: "#commands-own")
    Paragraph("`--target` builds for the other supported system, `aarch64-apple-darwin` or `x86_64-unknown-linux-gnu`. You supply a C compiler for it.")
    Link("Terminal", href: "#commands-cross")

    Heading("Run")
    Paragraph("`necrosis run` builds a program, starts it, and ends with its exit status. It takes `--release` and `--backend` as well.")
    Link("Terminal", href: "#commands-run")

    Heading("Test")
    Paragraph("`necrosis test` runs the cultures. The names contain the tome, such as `main::mismatch` or `tests::intake::groups_by_organ`.")
    Link("Terminal", href: "#commands-test")

    Heading("Preview and watch")
    Paragraph("`preview` opens a surface in the browser, or in a native window with `--native`. `watch` serves the web page and leaves your browser alone. Both follow your edits.")
    Link("Terminal", href: "#commands-watch")

    Heading("Autopsy")
    Paragraph("`necrosis autopsy` checks surfaces for contrast, labels, sizes and stray values. The other name is `lint`.")
    Link("Terminal", href: "#commands-autopsy")

    Heading("Format and document")
    Paragraph("`fmt` formats source files. `doc` turns `///` comments above declarations into HTML pages, with a picture of each surface that it can build.")
    Link("Terminal", href: "#commands-tidy")
    Paragraph("A file in the right format gives no output:")
    Link("Terminal", href: "#session-fmt")

    Heading("Packages")
    Paragraph("`necrosis debride` groups the same three commands: `necrosis debride add` and so on.")
    Link("Terminal", href: "#commands-dependencies")

    Heading("Clean and cache")
    Paragraph("Projects share compiled objects and downloaded packages in one folder. It is `~/Library/Caches/necrosis` on macOS and `~/.cache/necrosis` on Linux. If `XDG_CACHE_HOME` is set, it is `$XDG_CACHE_HOME/necrosis` on both. `NECROSIS_CACHE_DIR` names another folder.")
    Link("Terminal", href: "#commands-cache")
    Paragraph("The compiled objects may take 10 GB. Set `NECROSIS_CACHE_LIMIT_GB` for another limit. Do not clear the packages while a build runs.")

    Heading("Editor and compiler tools")
    Paragraph("`necrosis lsp` serves an editor. `necrosis mir` prints the middle form of a program, which the compiler makes between checking and machine code.")
    Link("Terminal", href: "#commands-mir")
}
