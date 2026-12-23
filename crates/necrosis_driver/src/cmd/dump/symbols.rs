//! Resolved names of whole projects.

use std::io::{self, Write};
use std::path::Path;

use necrosis_resolve::{Module, Reference, Resolved, SymbolId, Target};

use super::{placed_lesion, position, projects};

pub(super) fn write(out: &mut impl Write, manifest: &Path) -> io::Result<()> {
    for project in projects::read(manifest)? {
        writeln!(out, "project {}", project.name)?;
        let (modules, resolved) = project.resolve()?;
        write_resolved(out, &modules, &resolved)?;
    }
    Ok(())
}

fn write_resolved(out: &mut impl Write, modules: &[Module], resolved: &Resolved) -> io::Result<()> {
    for (id, symbol) in resolved.definitions.iter().enumerate() {
        write!(out, "symbol {id} ")?;
        match symbol.kind {
            Some(kind) => write!(out, "{kind:?}")?,
            None => write!(out, "Local")?,
        }
        writeln!(out, " {} {}", symbol.name, position(symbol.span))?;
    }
    for id in 0..resolved.definitions.len() {
        let mut variants: Vec<_> = resolved.variants(SymbolId(id)).collect();
        variants.sort_unstable_by_key(|&(_, ordinal)| ordinal);
        for (name, ordinal) in variants {
            writeln!(out, "member {id} {ordinal} {name}")?;
        }
    }
    references(out, "import", &resolved.import_references)?;
    for module in modules {
        for (name, target) in resolved.imported(module.file) {
            writeln!(out, "binding {} {name} {}", module.file.0, show(*target))?;
        }
    }
    for module in modules {
        for (name, target) in resolved.exports(module.file) {
            writeln!(out, "export {} {name} {}", module.file.0, show(*target))?;
        }
    }
    references(out, "use", &resolved.references)?;
    resolved
        .lesions
        .iter()
        .try_for_each(|lesion| placed_lesion(out, lesion))
}

fn references(out: &mut impl Write, label: &str, found: &[Reference]) -> io::Result<()> {
    found.iter().try_for_each(|reference| {
        writeln!(
            out,
            "{label} {} {} {}",
            reference.path.join("::"),
            position(reference.span),
            show(reference.target)
        )
    })
}

fn show(target: Target) -> String {
    match target {
        Target::Symbol(id) => format!("symbol {}", id.0),
        Target::Variant { tissue, ordinal } => format!("variant {} {ordinal}", tissue.0),
        Target::Module(file) => format!("tome {}", file.0),
        Target::Builtin(name) => format!("builtin {name}"),
    }
}
