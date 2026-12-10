tissue Counter {
    count: pulse[int],
}

surface CounterView(model: Counter) {
    Column(spacing: token.space.md) {
        Text("Count: {model.count}")
        Button("Increment", on_press: rite() {
            model.count = model.count + 1;
        })
    }
}
