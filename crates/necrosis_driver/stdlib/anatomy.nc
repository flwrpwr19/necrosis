expose surface Cavity(title: str, body: str) {
    padding: token.space.lg;
    background: token.paper;
    radius: token.radius.card;
    Column(spacing: token.space.sm) {
        Text(title) style type.heading { color: token.ink; }
        Text(body) style type.body { color: token.ink; }
    }
}

expose surface Clamp(label: str, disabled: bool, action: fn() -> void) {
    Button(label, disabled: disabled, on_press: action) {
        padding: token.space.sm;
        radius: token.radius.card;
        color: token.ink;
        background: token.paper;
        font: token.type.body;
    }
}

expose surface Membrane(title: str, body: str, trigger: str, dismiss: str) {
    Dialog(title, trigger: trigger, dismiss: dismiss) {
        padding: token.space.lg;
        radius: token.radius.card;
        background: token.paper;
        color: token.ink;
        Column {
            padding: token.space.md;
            Text(body) style type.body
        }
    }
}

expose surface Field(label: str, placeholder: str) {
    Column(spacing: token.space.sm) {
        Text(label) style type.body { color: token.ink; }
        Input(label: label, placeholder: placeholder) {
            padding: token.space.sm;
            radius: token.radius.card;
            color: token.ink;
            background: token.paper;
        }
    }
}
