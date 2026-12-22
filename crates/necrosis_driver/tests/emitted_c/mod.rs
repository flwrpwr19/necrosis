//! Runs a program through the C that the bootstrap reader emits.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// The reader to use in place of the release backend. `NECROSIS_TEST_EMITTED_C`
/// holds its absolute path.
pub fn reader() -> Option<OsString> {
    std::env::var_os("NECROSIS_TEST_EMITTED_C")
}

/// Builds `main.nc` in `root` and returns the command that starts it.
pub fn build(reader: &OsStr, root: &Path, sources: &[&str]) -> Command {
    let mir = Command::new(env!("CARGO_BIN_EXE_necrosis"))
        .current_dir(root)
        .args(["mir", "main.nc"])
        .output()
        .unwrap();
    succeeded(&mir);
    fs::write(root.join("main.mir"), mir.stdout).unwrap();
    let emitted = Command::new(reader)
        .env("NECROSIS_BOOTSTRAP_EMIT_C", "1")
        .stdin(Stdio::from(fs::File::open(root.join("main.mir")).unwrap()))
        .output()
        .unwrap();
    succeeded(&emitted);
    fs::write(root.join("main.c"), emitted.stdout).unwrap();
    // CC may name a compiler that adds sanitizers, as for the native backends.
    let compiler = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let build = Command::new(compiler)
        .current_dir(root)
        .args(["-std=c11", "-O1", "-Werror", "main.c"])
        .args(sources)
        .args(["-lm", "-o", "emitted"])
        .output()
        .unwrap();
    succeeded(&build);
    let mut command = Command::new(root.join("emitted"));
    command.current_dir(root).env("NECROSIS_DEBUG_LEAKS", "1");
    command
}

fn succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
