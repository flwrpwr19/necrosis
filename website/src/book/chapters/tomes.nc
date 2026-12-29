surface Chapter {
    Heading("Tomes and projects", level: 1)
    Paragraph("Split a program into files, and choose what each file shows to the others.")

    Heading("Files become tomes")
    Paragraph("In a project, `src/store/shelf.nc` is the tome `store::shelf`. Declarations are private to their tome. `expose` opens one to the others.")
    Link("src/store/shelf.nc", href: "#file-shelves/src/store/shelf.nc")

    Heading("Imports")
    Paragraph("`graft store::shelf;` imports the tome, so you write `shelf::free`. `graft store::shelf::Shelf;` imports one name. Add `as` and a name to rename an import.")
    Link("src/main.nc", href: "#file-shelves/src/main.nc")
    Paragraph("Give a vessel another name than an imported tome. A vessel called `shelf` would hide `shelf::free` in that rite.")

    Heading("Tests beside the project")
    Paragraph("Files in `tests/` see the exposed names of the project, as a user of your code does.")
    Link("tests/shelves.nc", href: "#file-shelves/tests/shelves.nc")

    Heading("The manifest")
    Paragraph("`Necrosis.toml` stands beside `src/`. Commands use the project in the current folder, or in the folder that you name.")
    Link("Necrosis.toml", href: "#file-shelves/Necrosis.toml")
    Link("Terminal", href: "#session-shelves")

    Heading("Private names")
    Paragraph("In this project, `src/shelf.nc` has a rite without `expose`, and `src/main.nc` calls it.")
    Link("src/shelf.nc", href: "#file-private/src/shelf.nc")
    Link("src/main.nc", href: "#file-private/src/main.nc")
    Link("Terminal", href: "#session-private")
}
