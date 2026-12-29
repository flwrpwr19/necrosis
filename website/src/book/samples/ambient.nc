graft std::ui;

tissue Scheme {
    text: color,
    panel: color,
}

surface Note(text: str) {
    padding: token.space.md;
    background: ambient (scheme).panel;
    Text(text) { color: ambient (scheme).text; }
}

surface Board {
    Column(spacing: token.space.md) {
        ambient scheme: Scheme = (Scheme { text: #14120F, panel: #E9E0D4 }) {
            Note("On paper")
        }
        ambient scheme: Scheme = (Scheme { text: #F4F1EA, panel: #282321 }) {
            Note("In the dark")
        }
    }
}

rite main() {
    ui::show(Board);
}
