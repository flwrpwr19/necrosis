tissue State {
    Fresh,
    Stored,
    Lost,
}

rite usable(state: State) -> bool {
    return match state {
        State::Fresh => true,
        State::Stored => true,
    };
}
