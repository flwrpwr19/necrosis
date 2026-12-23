//! The MIR of whole projects.
//!
//! A project has nothing here if a check finds an error or leaves a part out.

use std::io::{self, Write};
use std::path::Path;

use super::{position, projects};

pub(super) fn write(out: &mut impl Write, manifest: &Path) -> io::Result<()> {
    for project in projects::read(manifest)? {
        writeln!(out, "project {}", project.name)?;
        let Some(program) = project.verify()? else {
            continue;
        };
        match necrosis_ir::lower(&program) {
            Ok(program) => write!(out, "{program}")?,
            Err(error) => writeln!(out, "E904 {} {}", position(error.span), error.message)?,
        }
    }
    Ok(())
}
