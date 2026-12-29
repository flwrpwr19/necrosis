graft std::ui;

token motion.fade: duration = 180ms;
token motion.spring: duration = 560ms;
token motion.reveal: duration = 300ms;
token motion.stagger: duration = 75ms;
token motion.travel: length = 64px;

tissue Tray {
    open: pulse[int],
}

surface TrayView(tray: Tray) {
    background: token.paper;
    color: token.ink;
    padding: token.space.lg;
    transition: token.motion.fade;
    Column(spacing: token.space.md) {
        motion_layout: token.motion.fade;
        Button("Open or close", on_press: rite () {
            tray.open = 1 - tray.open;
        })
        Row(spacing: token.space.sm) {
            Text("Handle") {
                motion_spring: token.motion.spring;
                motion_distance: token.motion.travel;
                motion_frequency: 3.0;
                motion_damping: 0.55;
                motion_target: tray.open > 0;
            }
        }
        when tray.open > 0 {
            Column(spacing: token.space.sm) {
                motion_sequence: true;
                motion_stagger: token.motion.stagger;
                Text("Femur") { motion_keyframes: token.motion.reveal; }
                Text("Skull") { motion_keyframes: token.motion.reveal; }
                Text("Rib") { motion_keyframes: token.motion.reveal; }
            }
        }
    }
}

rite main() {
    ui::show(TrayView(Tray { open: pulse(0) }));
}
