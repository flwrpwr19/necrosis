//! What inference finds in whole projects.
//!
//! A project whose names do not resolve has only its lesions here.

use std::io::{self, Write};
use std::path::Path;

use necrosis_diags::Severity;
use necrosis_infer::{infer, Inferred};
use necrosis_resolve::{Resolved, SymbolId};

use super::{placed_lesion, position, projects, tree};

pub(super) fn write(out: &mut impl Write, manifest: &Path) -> io::Result<()> {
    for project in projects::read(manifest)? {
        writeln!(out, "project {}", project.name)?;
        let (_, resolved) = project.resolve()?;
        write_inferred(out, &resolved, &infer(&resolved))?;
    }
    Ok(())
}

fn write_inferred(out: &mut impl Write, resolved: &Resolved, found: &Inferred) -> io::Result<()> {
    for (id, symbol) in resolved.definitions.iter().enumerate() {
        let ty = found
            .symbol(SymbolId(id))
            .or_else(|| found.local(&symbol.name, symbol.span));
        if let Some(ty) = ty {
            writeln!(out, "type {id} {ty}")?;
        }
    }
    let is_checked = resolved
        .lesions
        .iter()
        .all(|lesion| lesion.severity != Severity::Error);
    for (_, parsed) in resolved.tomes.iter().filter(|_| is_checked) {
        out.write_all(tree::render_typed(&parsed.tome, found).as_bytes())?;
    }
    for &span in &found.deferred {
        writeln!(out, "deferred {}", position(span))?;
    }
    found
        .lesions
        .iter()
        .try_for_each(|lesion| placed_lesion(out, lesion))
}
