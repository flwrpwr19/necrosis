graft std::ui;

surface Cell(name: str) {
    background: token.accent;
    color: #FFFFFF;
    padding: token.space.sm;
    Text(name)
}

surface Cabinet {
    background: token.paper;
    color: token.ink;
    padding: token.space.lg;
    when width < 420px { padding: token.space.sm; }
    Column(spacing: token.space.md) {
        Row(spacing: token.space.sm) {
            Text("Cabinet") style type.heading
            Spacer()
            Text("6 drawers")
        }
        Grid(columns: 3, spacing: token.space.sm) {
            Cell("A1")
            Cell("A2")
            Cell("A3")
            Cell("B1")
            Cell("B2")
            Cell("B3")
        }
        Scroll {
            height: 96px;
            Column(spacing: token.space.sm) {
                Text("Monday: femur")
                Text("Tuesday: skull")
                Text("Wednesday: rib")
                Text("Thursday: jaw")
                Text("Friday: spine")
            }
        }
        Overlay {
            Cell("Back")
            Text("Front")
        }
    }
}

rite main() {
    ui::show(Cabinet);
}
