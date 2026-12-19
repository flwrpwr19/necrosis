graft std::ui;

token ink: color = #1B2831 { dark = #E2ECED; }
token paper: color = #F1F4EB { dark = #121E25; }

/// The Field Notes project site.
expose surface ShowcaseHome {
    padding: token.space.lg;
    background: token.paper;
    color: token.ink;
    Column(spacing: token.space.md) {
        Text("Field Notes") style type.display
        Text("Tally observations and flag what needs a second look.")
        Link("Open Field Notes", href: "app.html")
        Link("Read the Field Notes reference", href: "reference/index.html")
        Link("Necrosis language documentation", href: "../docs/specification.html")
    }
}
