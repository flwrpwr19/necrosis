surface Chapter {
    Heading("Packages", level: 1)
    Paragraph("Share code between projects through Git. A package is a repository with a manifest and a version tag.")

    Heading("Write a library")
    Paragraph("A library has `src/lib.nc` in place of `src/main.nc`. Other projects see what it exposes.")
    Link("arithmetic/src/lib.nc", href: "#file-arithmetic/src/lib.nc")
    Paragraph("The version in the manifest and the Git tag must agree: `1.2.0` goes with `v1.2.0`.")
    Link("arithmetic/Necrosis.toml", href: "#file-arithmetic/Necrosis.toml")

    Heading("Use it")
    Paragraph("The program imports the library under its project name.")
    Link("totals/src/main.nc", href: "#file-totals/src/main.nc")
    Paragraph("Tag the library, then add it to the program. Here both projects stand side by side.")
    Link("Terminal", href: "#session-packages")
    Paragraph("`^1.2` accepts version 1.2 and later versions below 2. For a library on GitHub, write `gh:OWNER/REPO` in place of the path. An HTTPS or SSH address works too.")

    Heading("The lock file")
    Paragraph("`necrosis add` writes the exact commit to `Necrosis.lock`. Commit this file, so that other people build with the same code. `necrosis update` moves to newer versions within your limits, and `necrosis remove arithmetic` drops the library.")
    Paragraph("Put a library that only your cultures use under `[dev-dependencies]` in the manifest.")
}
