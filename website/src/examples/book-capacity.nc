graft std::ui;

tissue Tray { samples: pulse[int], }

surface CapacityLesson(tray: Tray) {
    derived full: bool = tray.samples >= 3;
    derived remaining: int = 3 - tray.samples;

    Column(spacing: token.space.md) {
        padding: token.space.lg;
        background: token.paper;
        color: token.ink;
        Text("Limit a specimen tray to three samples") style type.heading
        Text("Add samples until the tray is full. Then empty it to start again.") style type.body
        Text("Open slots: {remaining}") style type.body
        Button("Add sample", disabled: full, on_press: rite() {
            tray.samples = tray.samples + 1;
        })
        Button("Empty tray", disabled: tray.samples == 0, on_press: rite() {
            tray.samples = 0;
        })
        when full {
            Text("The tray is full.") style type.body
        }
    }
}

rite main() {
    ui::show(CapacityLesson(Tray { samples: pulse(0) }));
}
