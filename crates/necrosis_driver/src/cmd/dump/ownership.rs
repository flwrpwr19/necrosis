//! What the check of moves and borrows finds in whole projects.
//!
//! A project with an error in its names or types has nothing here.

use std::io::{self, Write};
use std::path::Path;

use necrosis_infer::infer;

use super::{placed_lesion, position, projects};

pub(super) fn write(out: &mut impl Write, manifest: &Path) -> io::Result<()> {
    for project in projects::read(manifest)? {
        writeln!(out, "project {}", project.name)?;
        let (_, resolved) = project.resolve()?;
        let found = necrosis_borrow::check(&resolved, &infer(&resolved));
        for &span in &found.deferred {
            writeln!(out, "deferred {}", position(span))?;
        }
        for lesion in &found.lesions {
            placed_lesion(out, lesion)?;
        }
    }
    Ok(())
}
