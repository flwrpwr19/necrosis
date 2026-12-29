graft std::ui;

token ink: color = #1B2831 { dark = #E2ECED; }
token paper: color = #F1F4EB { dark = #121E25; }
token label.tint: color = #D9E4D0 { dark = #24363A; }
token space.md: length = 20px;
token radius.label: length = 6px;
token type.label: text_style = { size: 18px, weight: 600, leading: 1.4 };

surface Label(text: str) {
    background: token.label.tint;
    radius: token.radius.label;
    padding: token.space.md;
    Text(text) {
        font: token.type.label;
        color: token.ink;
    }
}

surface Drawer {
    background: token.paper;
    padding: token.space.lg;
    Row(spacing: token.space.md) {
        Label("Femur")
        Label("Skull")
    }
}

rite main() {
    ui::show(Drawer);
}
