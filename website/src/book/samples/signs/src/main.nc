graft std::ui;
graft theme;

surface Sign {
    background: token.paper;
    color: token.ink;
    padding: token.space.lg;
    Text("Specimen room") style type.heading
}

rite main() {
    ui::show(Sign);
}
