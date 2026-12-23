//! Resolved names of whole projects, which a manifest lists.
//!
//! Each line of a manifest starts a project or adds a tome to it:
//!
//! ```text
//! project NAME
//! tome MODULE PATH
//! package MODULE PATH
//! std NAME PATH
//! ```
//!
//! A `package` tome belongs to a dependency, and a `std` tome comes with the
//! compiler. Tomes are numbered from 0 in each project.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use necrosis_diags::{FileId, Span};
use necrosis_resolve::{query::Database, Module, Reference, Resolved, SymbolId, Target};

use crate::cmd::{at_path, check::read_source};

struct Project {
    name: String,
    tomes: Vec<(Module, PathBuf)>,
}

pub(super) fn write(out: &mut impl Write, manifest: &Path) -> io::Result<()> {
    let text = fs::read_to_string(manifest).map_err(|error| at_path(manifest, &error))?;
    for project in projects(manifest, &text)? {
        writeln!(out, "project {}", project.name)?;
        let mut database = Database::default();
        let mut modules = Vec::with_capacity(project.tomes.len());
        for (module, path) in project.tomes {
            database.set_source(module.file, &read_source(&path)?);
            modules.push(module);
        }
        write_resolved(out, &modules, &database.resolve(&modules))?;
    }
    Ok(())
}

fn projects(manifest: &Path, text: &str) -> io::Result<Vec<Project>> {
    let mut projects: Vec<Project> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let malformed = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}:{}: malformed manifest entry",
                    manifest.display(),
                    index + 1
                ),
            )
        };
        let (kind, rest) = line.split_once(' ').ok_or_else(malformed)?;
        if kind == "project" {
            projects.push(Project {
                name: rest.into(),
                tomes: Vec::new(),
            });
            continue;
        }
        let project = projects.last_mut().ok_or_else(malformed)?;
        let (name, path) = rest.split_once(' ').ok_or_else(malformed)?;
        let file = FileId(u32::try_from(project.tomes.len()).map_err(|_| malformed())?);
        let module = match kind {
            "tome" => Module::new(file, name.split("::")),
            "package" => Module::new(file, name.split("::")).in_package(),
            "std" => Module::bundled_std(file, name),
            _ => return Err(malformed()),
        };
        project.tomes.push((module, path.into()));
    }
    Ok(projects)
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
    for lesion in &resolved.lesions {
        writeln!(
            out,
            "{} {} {}",
            lesion.code,
            position(lesion.span),
            lesion.message
        )?;
        super::advice(out, lesion)?;
        for &span in &lesion.reckoning {
            writeln!(out, "  reckoning {}", position(span))?;
        }
    }
    Ok(())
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

fn position(span: Span) -> String {
    format!("{} {} {}", span.file.0, span.start, span.end)
}

fn show(target: Target) -> String {
    match target {
        Target::Symbol(id) => format!("symbol {}", id.0),
        Target::Variant { tissue, ordinal } => format!("variant {} {ordinal}", tissue.0),
        Target::Module(file) => format!("tome {}", file.0),
        Target::Builtin(name) => format!("builtin {name}"),
    }
}
