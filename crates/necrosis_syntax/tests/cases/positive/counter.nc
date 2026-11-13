graft std::ui;

tissue Counter {
    count: pulse[int],
}

surface CounterView(model: Counter) {
    padding: token.space.lg;
    background: token.paper;

    Column(spacing: token.space.md) {
        Text("Count: {model.count}") style type.heading
        Button("Increment", on_press: rite() { model.count = model.count + 1 })
    }
}

rite main() -> void {
    ui::show(CounterView(Counter { count: pulse(0) }));
}
