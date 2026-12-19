graft std::ui;
graft std::ui::anatomy::Cavity;
graft std::ui::anatomy::Field;

token ink: color = #1B2831 { dark = #E2ECED; }
token paper: color = #F1F4EB { dark = #121E25; }
token notes.spacing: length = 16px;
token notes.margin: length = 24px;

expose tissue Notebook {
    observations: pulse[int],
    flagged: pulse[int],
    cleared: pulse[int],
}

/// A field log for tallying observations during a session.
expose surface FieldNotes(log: Notebook) {
    background: token.paper;
    color: token.ink;
    padding: token.notes.margin;

    Column(spacing: token.notes.spacing) {
        Text("Field notes") style type.heading
        Cavity("Observation log", "Keep a tally of observations and flag entries for a second look.")
        Field("Session name", "Untitled session")
        Text("Observations: {log.observations}")
        Text("Flagged: {log.flagged}")
        Text("Clear: {log.cleared}")
        Row(spacing: token.notes.spacing) {
            Button("Record clear", on_press: rite () {
                log.observations = log.observations + 1;
                log.cleared = log.cleared + 1
            })
            Button("Record flagged", on_press: rite () {
                log.observations = log.observations + 1;
                log.flagged = log.flagged + 1
            })
        }
        when log.flagged > 0 {
            Text("Review the flagged observations before closing the session.")
        }
        Button("Reset tally", on_press: rite () {
            log.observations = 0;
            log.flagged = 0;
            log.cleared = 0
        })
    }
}
