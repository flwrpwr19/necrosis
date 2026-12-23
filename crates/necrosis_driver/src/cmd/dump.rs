//! Writes one compiler stage as text, for comparison with `compiler/`.

mod mir;
mod ownership;
mod projects;
mod symbols;
mod tree;
mod types;

use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use necrosis_diags::{FileId, Lesion, Span};
use necrosis_syntax::{lex, parse_tome};

use crate::cli::Stage;

pub(crate) fn write(stage: Stage, paths: &[PathBuf]) -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for path in paths {
        match stage {
            Stage::Tokens => {
                let source = source(&mut out, path)?;
                tokens(&mut out, &source)?;
            }
            Stage::Tree => {
                let parsed = parse_tome(FileId(0), &source(&mut out, path)?);
                out.write_all(tree::render(&parsed.tome).as_bytes())?;
                lesions(&mut out, &parsed.lesions)?;
            }
            Stage::Symbols => symbols::write(&mut out, path)?,
            Stage::Mir => mir::write(&mut out, path)?,
            Stage::Ownership => ownership::write(&mut out, path)?,
            Stage::Types => types::write(&mut out, path)?,
        }
    }
    out.flush()
}

fn source(out: &mut impl Write, path: &Path) -> io::Result<String> {
    let source = fs::read_to_string(path).map_err(|error| super::at_path(path, &error))?;
    writeln!(out, "file {}", path.display())?;
    Ok(source)
}

/// Payloads never hold a line break, so each token fits on one line.
fn tokens(out: &mut impl Write, source: &str) -> io::Result<()> {
    let lexed = lex(FileId(0), source);
    for token in &lexed.tokens {
        write!(
            out,
            "{:?} {} {}",
            token.kind, token.span.start, token.span.end
        )?;
        if token.text.is_empty() {
            writeln!(out)?;
        } else {
            writeln!(out, " {}", token.text)?;
        }
    }
    lesions(out, &lexed.lesions)
}

fn lesions(out: &mut impl Write, found: &[Lesion]) -> io::Result<()> {
    found.iter().try_for_each(|found| lesion(out, found))
}

fn lesion(out: &mut impl Write, lesion: &Lesion) -> io::Result<()> {
    let Lesion {
        code,
        span,
        message,
        ..
    } = lesion;
    writeln!(out, "{code} {} {} {message}", span.start, span.end)?;
    advice(out, lesion)
}

fn position(span: Span) -> String {
    format!("{} {} {}", span.file.0, span.start, span.end)
}

/// A lesion of a project, where each place names its tome.
fn placed_lesion(out: &mut impl Write, lesion: &Lesion) -> io::Result<()> {
    let place = position(lesion.span);
    writeln!(out, "{} {place} {}", lesion.code, lesion.message)?;
    advice(out, lesion)?;
    lesion
        .reckoning
        .iter()
        .try_for_each(|&span| writeln!(out, "  reckoning {}", position(span)))
}

fn advice(out: &mut impl Write, lesion: &Lesion) -> io::Result<()> {
    for (label, text) in [("cause", &lesion.cause), ("prognosis", &lesion.prognosis)] {
        if let Some(text) = text {
            writeln!(out, "  {label}: {text}")?;
        }
    }
    Ok(())
}
