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
    Paragraph("`when width < 420px` applies its properties when there is little room. You can also put widgets in such a block to show them at that width.")
    Paragraph("On the web, the room is the width of the page, or the `width` that you set beside the `when`. A card in a narrow column does not notice the column: give the card a `width` of its own.")
    Paragraph("The page uses container queries. Set `media-query-fallback = true` under `[web]` in the manifest to support browsers without them.")
}
