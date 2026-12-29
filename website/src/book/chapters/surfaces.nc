surface Chapter {
    Heading("Surfaces", level: 1)
    Paragraph("Describe a user interface in the language itself. There is no separate template or style sheet.")

    Heading("A first surface")
    Paragraph("A `surface` holds widgets. `ui::show` in `main` picks the one to open.")
    Link("greeting.nc", href: "#web-greeting")
    Paragraph("The box is the page that this program compiled to. We changed only its font, here and in the other samples.")

    Heading("Open it in a browser")
    Paragraph("`necrosis preview` opens the page and updates it each time you save the file. Press Ctrl+C to stop.")
    Link("Terminal", href: "#commands-preview-greeting")
    Paragraph("`necrosis build --web` writes one HTML file that you can put on any web server.")
    Link("Terminal", href: "#session-greeting")

    Heading("Surfaces inside surfaces")
    Paragraph("A surface can take parameters. Use it by name, like a widget. Lines such as `padding: token.space.md;` set properties of the surface or widget around them, and the values that start with `token` come from the theme.")
    Link("card.nc", href: "#web-card")
    Paragraph("In text, braces insert a value: `Text(\"{{title}} on shelf {{number}}\")`. Double the braces to print them.")
}
