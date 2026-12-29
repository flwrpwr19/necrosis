surface Chapter {
    Heading("Components", level: 1)
    Paragraph("Use the built-in widgets for text, forms and dialogs, and the ready-made surfaces of the anatomy tome.")

    Heading("Built-in widgets")
    Paragraph("On the web, each widget becomes the HTML element made for it: a `Heading` becomes `h1` to `h6`, a `Button` a `button`, a `Link` an `a`.")
    Link("components.nc", href: "#web-components")
    Paragraph("`Text` is a piece of text without a role. Use `Heading` and `Paragraph` for a page that people read. `Dialog` brings the button that opens it and the button that closes it.")

    Paragraph("Give a link its own color, as here. Browsers draw links in a dark blue that is hard to read on dark paper.")

    Heading("Anatomy")
    Paragraph("`std::ui::anatomy` has four surfaces with a finished look.")
    List {
        Text("`Cavity` is a panel with a title, a text and your content.")
        Text("`Clamp` is a button.")
        Text("`Membrane` is a dialog.")
        Text("`Field` is an input with a visible label.")
    }
    Link("anatomy.nc", href: "#web-anatomy")
    Paragraph("They use the standard tokens, so your own `paper`, `ink` or `radius.card` changes them too.")

    Heading("All properties")
    Paragraph("The library chapter lists the arguments of each widget.")
    Link("Widgets", href: "library.html#std-ui")
}
