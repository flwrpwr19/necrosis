// greet.nc — a native window with one line of UI
graft std::ui;

surface Greet {
    Text("Hello, necrosis") style type.display
}

rite main() -> void {
    ui::show(Greet);
}
