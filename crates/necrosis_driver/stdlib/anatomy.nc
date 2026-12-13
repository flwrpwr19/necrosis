/// Display a titled panel with body text on the theme paper color.
expose surface Cavity(title: str, body: str) {
    padding: token.space.lg;
    background: token.paper;
    radius: token.radius.card;
    Column(spacing: token.space.sm) {
        Text(title) style type.heading { color: token.ink; }
        Text(body) style type.body { color: token.ink; }
    }
}

/// Display a labeled button and call action when pressed while enabled.
expose surface Clamp(label: str, disabled: bool, action: fn() -> void) {
    Button(label, disabled: disabled, on_press: action) {
        padding: token.space.sm;
        radius: token.radius.card;
        color: token.ink;
        background: token.paper;
        font: token.type.body;
    }
}

/// Show a dialog with separate labels for the trigger and dismiss controls.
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

/// Pair an input with a visible label and placeholder.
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
