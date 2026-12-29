surface Chapter {
    Heading("Tokens and themes", level: 1)
    Paragraph("Name your colors, distances and type sizes once. Surfaces refer to the names.")

    Heading("Declare tokens")
    Paragraph("A token has a type and a value. A color can have a second value for dark mode, which the page uses when the reader's system asks for it. This page's samples follow your system.")
    Link("theme.nc", href: "#web-theme")
    Paragraph("The types are `color`, `length`, `duration` and `text_style`. Your token replaces a standard one with the same name. Here `space.md` is 20 pixels, and `space.lg` is still the standard 24.")
    Link("The standard tokens", href: "library.html#std-theme")

    Heading("Share a theme")
    Paragraph("Put the tokens in a tome of their own, expose them, and import the tome.")
    Link("src/theme.nc", href: "#file-signs/src/theme.nc")
    Link("src/main.nc", href: "#file-signs/src/main.nc")
    Link("Terminal", href: "#session-signs")

    Heading("Style one widget")
    Paragraph("Follow a widget with a block to set its properties. `style type.heading` before the block sets the font, size and line height from one token.")
    List {
        Text("Color: `color`, `background`, `opacity`")
        Text("Size: `width`, `height`, `padding`, `radius`")
        Text("Type: `font`")
    }

    Heading("Ambient values")
    Paragraph("An `ambient` value reaches all surfaces inside its block, so you need no parameter on each level. The inner surface reads it by its type.")
    Link("ambient.nc", href: "#web-ambient")
}
