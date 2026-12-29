surface Chapter {
    Heading("Calling C", level: 1)
    Paragraph("Call C functions from Necrosis, and Necrosis rites from C.")

    Heading("Both directions")
    Paragraph("`extern \"C\" rite` with a semicolon announces a C function. With a body, it gives C a rite to call.")
    Link("src/main.nc", href: "#file-bridge/src/main.nc")
    Link("bridge.c", href: "#file-bridge/bridge.c")

    Heading("Name the C files")
    Paragraph("List the C sources in the manifest. `necrosis` compiles them with your system's C compiler and links them in.")
    Link("Necrosis.toml", href: "#file-bridge/Necrosis.toml")
    Link("Terminal", href: "#session-bridge")

    Heading("What can cross")
    Paragraph("Parameters are `int`, which C sees as `int64_t`. A result is `int` or `void`. Text, records and references cannot cross yet.")
    Paragraph("The compiler cannot check C code. Make sure that the two declarations agree.")
}
