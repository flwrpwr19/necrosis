graft std::ui;

tissue PreviewState {
    count: pulse[int],
}

surface PreviewCounter(model: PreviewState) {
    padding: 20px;
    Column(spacing: 12px) {
        Text("Count: {model.count}")
        Button("Increment", on_press: rite() {
            model.count = model.count + 1;
        })
    }
}

rite main() { ui::show(PreviewCounter(PreviewState { count: pulse(0) })); }
