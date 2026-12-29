graft std::ui;

surface Card(title: str, note: str) {
    padding: token.space.md;
    Column(spacing: token.space.sm) {
        Text(title) style type.heading
        Text(note) style type.body
    }
}

surface Shelf {
    background: token.paper;
    color: token.ink;
    Column(spacing: token.space.md) {
        Card("Femur", "Shelf 2, tray 7")
        Card("Skull", "Shelf 1, tray 3")
    }
}

rite main() {
    ui::show(Shelf);
}
