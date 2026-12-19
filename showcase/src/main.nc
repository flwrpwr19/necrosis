graft std::ui;
graft field_notes::FieldNotes;
graft field_notes::Notebook;

rite main() {
    ui::show(FieldNotes(Notebook { observations: pulse(0), flagged: pulse(0), cleared: pulse(0) }));
}
