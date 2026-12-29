graft std::ui;
graft std::ui::anatomy::Cavity;
graft std::ui::anatomy::Clamp;
graft std::ui::anatomy::Field;
graft std::ui::anatomy::Membrane;

tissue Ledger {
    entries: pulse[int],
}

surface FieldNotes(ledger: Ledger) {
    background: token.paper;
    color: token.ink;
    padding: token.space.lg;
    Column(spacing: token.space.md) {
        Cavity("Field notes", "Record what you found and where.") {
            Column(spacing: token.space.md) {
                Field("Specimen", "Untitled")
                Clamp("Count entry", false, rite () {
                    ledger.entries = ledger.entries + 1;
                })
                Text("Entries: {ledger.entries}")
            }
        }
        Membrane("Handling", "Label a specimen before you store it.", "Read the rules", "Close")
    }
}

rite main() {
    ui::show(FieldNotes(Ledger { entries: pulse(0) }));
}
