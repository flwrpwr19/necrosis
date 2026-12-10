graft std::ui;
graft std::ui::anatomy::Clamp;
graft std::ui::anatomy::Cavity;
graft std::ui::anatomy::Field;
graft std::ui::anatomy::Membrane;

token motion.quick: duration = 160ms;
token panel.tint: color = #E9E0D4 { dark = #282321; }

tissue Ledger { entries: pulse[int], }

surface FieldNotes(ledger: Ledger) {
    background: token.paper;
    color: token.ink;
    Column(spacing: token.space.md) {
        padding: token.space.lg;
        transition: token.motion.quick;
        background: token.paper;
        when width > 720px { background: token.panel.tint; }
        Cavity("Field notes", "Record a specimen name and location.") {
            Column(spacing: token.space.md) {
                padding: token.space.md;
                Field("Specimen name", "Untitled")
                Field("Location", "Collection site")
                Row(spacing: token.space.md) {
                    Clamp("Count entry", false, rite() { ledger.entries = ledger.entries + 1 })
                    Clamp("Archive", true, rite() { ledger.entries = ledger.entries + 10 })
                }
                Text("Entries reviewed: {ledger.entries}") style type.body
            }
        }
        Membrane("Handling notes", "Label each specimen before storing it.",
            "Read handling notes", "Return to field notes")
    }
}

rite main() { ui::show(FieldNotes(Ledger { entries: pulse(0) })); }
