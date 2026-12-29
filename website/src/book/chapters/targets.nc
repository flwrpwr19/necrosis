surface Chapter {
    Heading("Web, WebAssembly and native", level: 1)
    Paragraph("Compile a surface to a web page, a rite to a WebAssembly module, or open a surface in a native window.")

    Heading("A web page")
    Paragraph("`necrosis build --web` writes `target/web/index.html`, with the styles and any code inside. A surface without events contains no script. Event handlers become small WebAssembly modules in the same file.")
    Paragraph("While you work, let the compiler serve the page. It reloads what you changed and keeps the values of the pulses.")
    Link("Terminal", href: "#commands-watch")
    Paragraph("In a project, the page starts in `web/main.nc` if there is one, and it can import the tomes in `src/`. `--surface NAME` picks another surface that takes no parameters.")

    Heading("This book")
    Paragraph("The chapters are Necrosis surfaces. `necrosis build --web` compiles their text, and the site adds the frame, the samples and the menu.")

    Heading("A WebAssembly module")
    Paragraph("`necrosis build --wasm` turns `main` into a function that JavaScript can call. It takes and returns `int` or `bool`, and it can take `str`.")
    Link("filter.nc", href: "#file-filter.nc")
    Link("filter.mjs", href: "#file-filter.mjs")
    Link("Terminal", href: "#session-wasm")
    Paragraph("An `int` is a `BigInt` in JavaScript, which is why the script writes `21n`.")

    Heading("A native window")
    Paragraph("The native renderer is a preview. Build the toolchain with the `native-preview` feature, in the folder with its source, and open a surface. `--pulse` sets a value to start with.")
    Link("Terminal", href: "#commands-native")
    Paragraph("The window shows `Text`, `Button`, `Input`, `Row`, `Column`, `Grid`, `Scroll`, `Overlay` and `Spacer`. It refuses `Heading`, `Paragraph`, `Link`, `List`, `Dialog` and ambient values.")
    Paragraph("You cannot build a program with a native window yet. `necrosis build` stops with this error:")
    Link("Terminal", href: "#session-native-gui")
}
