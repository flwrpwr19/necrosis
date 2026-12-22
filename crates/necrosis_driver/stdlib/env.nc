graft intrinsic::env as raw;
graft intrinsic::collections::Vec;

/// List the arguments given to the program, without the program's own name.
expose rite args() -> Vec[str] {
    return raw::args();
}
