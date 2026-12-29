graft std::ui;

tissue Intake {
    accepted: pulse[int],
    refused: pulse[int],
}

surface IntakeView(intake: Intake) {
    derived total: int = intake.accepted + intake.refused;
    derived mood: str = if intake.refused > intake.accepted {
        "Check the source"
    } else {
        "All in order"
    };

    background: token.paper;
    color: token.ink;
    padding: token.space.lg;
    Column(spacing: token.space.md) {
        Text("{total} seen, {intake.refused} refused") style type.heading
        Text("{mood}") style type.body
        Row(spacing: token.space.sm) {
            Button("Accept", on_press: rite () {
                intake.accepted = intake.accepted + 1;
            })
            Button("Refuse", on_press: rite () {
                intake.refused = intake.refused + 1;
            })
            Button("Start again", disabled: total == 0, on_press: rite () {
                intake.accepted = 0;
                intake.refused = 0;
            })
        }
        when intake.refused >= 3 {
            Text("Three refusals. Call the collector.") style type.body
        }
    }
}

rite main() {
    ui::show(IntakeView(Intake { accepted: pulse(0), refused: pulse(0) }));
}
