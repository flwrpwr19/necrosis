surface Chapter {
    Heading("Layout", level: 1)
    Paragraph("Arrange widgets in rows, columns, grids and layers, and adapt them to the space they get.")

    Heading("The containers")
    List {
        Text("`Row` and `Column` put widgets beside or below each other. `spacing` sets the gap.")
        Text("`Grid` fills a number of `columns`, line by line.")
        Text("`Spacer` takes the space that is left and pushes its neighbors apart.")
        Text("`Scroll` shows part of a long content. Give it a `height`.")
        Text("`Overlay` puts its children on top of each other. The last one is in front.")
    }
    Link("layout.nc", href: "#web-layout")

    Heading("Narrow screens")
    Paragraph("`when width < 420px` applies its properties when the surface itself is narrow, not the window. A card in a narrow sidebar can then look like a card on a phone. You can also put widgets in such a block to show them at that width.")
    Paragraph("On the web this uses container queries. Set `media-query-fallback = true` under `[web]` in the manifest to support browsers without them.")
}
