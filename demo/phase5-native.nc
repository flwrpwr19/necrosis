tissue Counter {
    count: pulse[int],
    name: pulse[str],
}

token space.md: length = 12px;
token type.heading: text_style = { font: "Noto Sans Hebrew", size: 22px, weight: 600, leading: 1.4 };

surface CounterHeading(model: Counter, prefix: str) {
    Text("{prefix}: {model.count}") style type.heading
}

surface CounterAction(label: str, press: fn()) {
    Button(label, on_press: press)
}

surface CounterView(model: Counter) {
    padding: 20px;
    Column(spacing: token.space.md) {
        CounterHeading(model, "Count")
        Row(spacing: 8px) {
            CounterAction("Increment", press: rite() {
                model.count = model.count + 1;
            })
            Button("Reset", on_press: rite() {
                model.count = 0;
                model.name = "";
            })
        }
        Input(label: "Name", value: model.name, on_change: rite(value: str) {
            model.name = value;
        })
        Text("Hello, {model.name}!")
    }
}
