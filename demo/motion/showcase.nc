graft std::ui;
graft std::ui::anatomy::Clamp;
graft std::ui::anatomy::Cavity;
graft std::ui::anatomy::Field;

tissue ShowcaseState {
    stage: pulse[int],
}

token motion.spring: duration = 560ms;
token motion.reveal: duration = 300ms;
token motion.layout: duration = 240ms;
token motion.stagger: duration = 75ms;
token motion.travel: length = 64px;

surface Showcase(state: ShowcaseState) {
    color: token.ink;
    background: token.paper;

    Column(spacing: token.space.md) {
        padding: token.space.lg;
        motion_layout: token.motion.layout;
        Cavity("Motion study", "Toggle the specimen tray to reverse the spring or replay the reveal.")
        Field("Specimen name", "Anonymous specimen")
        Clamp("Toggle specimen tray", false, rite() { state.stage = 1 - state.stage })
        Text("Suture position") {
            motion_spring: token.motion.spring;
            motion_distance: token.motion.travel;
            motion_frequency: 3.0;
            motion_damping: 0.55;
            motion_target: state.stage > 0;
        }

        when state.stage > 0 {
            Column(spacing: token.space.sm) {
                motion_sequence: true;
                motion_stagger: token.motion.stagger;
                Text("Specimen A") { motion_keyframes: token.motion.reveal; }
                Text("Specimen B") { motion_keyframes: token.motion.reveal; }
                Text("Specimen C") { motion_keyframes: token.motion.reveal; }
            }
        }

        Text("End of tray")
    }
}

rite main() -> void {
    ui::show(Showcase(ShowcaseState { stage: pulse(0) }));
}
