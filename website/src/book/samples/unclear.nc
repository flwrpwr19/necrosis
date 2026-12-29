graft std::ui;

token faint: color = #BBBBBB;
token sheet: color = #FFFFFF;

surface Unclear {
    background: token.sheet;
    color: token.faint;
    Column(spacing: 16px) {
        Text("Pale text")
        Input(placeholder: "Name")
        Button("x") {
            width: 20px;
            height: 20px;
        }
    }
}

rite main() {
    ui::show(Unclear);
}
