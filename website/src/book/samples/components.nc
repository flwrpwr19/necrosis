graft std::ui;

surface Register {
    background: token.paper;
    color: token.ink;
    padding: token.space.lg;
    Column(spacing: token.space.md) {
        Heading("Register a specimen", level: 1)
        Paragraph("Every field has a label that a screen reader can say.")
        Input(label: "Name", placeholder: "Femur")
        List(ordered: true) {
            Text("Weigh the specimen")
            Text("Write the label")
        }
        Row(spacing: token.space.sm) {
            Button("Save", disabled: true)
            Dialog("Handling", trigger: "Read the rules", dismiss: "Close") {
                Text("Wear gloves.")
            }
        }
        Link("Necrosis on GitHub", href: "https://github.com/flwrpwr19/necrosis") { color: token.ink; }
    }
}

rite main() {
    ui::show(Register);
}
