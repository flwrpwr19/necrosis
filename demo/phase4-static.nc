graft std::ui;

token ink: color = #15221F { dark = #EDF5EE; }
token paper: color = #EDF5EE { dark = #15221F; }

tissue Specimen {
    count: pulse[int],
}

surface SpecimenLabel(text: str) {
    Text(text) style type.body { color: token.ink }
}

surface FieldNotes(specimen: Specimen) {
    background: token.paper;
    color: token.ink;
    padding: 24px;

    derived doubled: int = specimen.count * 2;

    Column(spacing: token.space.md) {
        Text("Field notes") style type.heading
        SpecimenLabel("Static surface preview")
        Text("Observed: {specimen.count}. Doubled: {doubled}.")
        Input(label: "Recording name", placeholder: "Untitled")
        when width < 600px {
            padding: 8px;
            Text("Compact reading")
        }
    }
}

rite main() {
    ui::show(FieldNotes(Specimen { count: pulse(3) }));
}
