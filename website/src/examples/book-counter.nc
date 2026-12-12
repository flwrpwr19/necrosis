graft std::ui;

tissue Model { count: pulse[int], }

surface Counter(model: Model) {
    Column(spacing: token.space.md) {
        padding: token.space.md;
        Text("Recorded samples: {model.count}") style type.heading
        Button("Record a sample", on_press: rite() {
            model.count = model.count + 1;
        })
    }
}

rite main() {
    ui::show(Counter(Model { count: pulse(0) }));
}
