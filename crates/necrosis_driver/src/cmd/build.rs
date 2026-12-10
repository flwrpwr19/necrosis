use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use necrosis_codegen::{CBinding, CLinkage, CodegenError, Options};
use necrosis_diags::{Lesion, Renderer, Severity, SourceMap, Span};
use necrosis_ir::Program;
use necrosis_resolve::{query::SymbolKind, Definition, SymbolId};
use necrosis_syntax::TomeItem;

use super::{
    at_path,
    check::{check, Mode},
    manifest,
};

pub(crate) fn compile(path: &Path, color: bool, dump_mir: bool) -> io::Result<bool> {
    if let Some(artifact) = build(path, color, dump_mir, false)? {
        println!("Built {}", artifact.destination.display());
        Ok(true)
    } else {
        Ok(false)
    }
}

pub(crate) fn run(path: &Path, color: bool) -> io::Result<ExitCode> {
    let Some(artifact) = build(path, color, false, true)? else {
        return Ok(ExitCode::FAILURE);
    };
    let executable = artifact.private_path();
    let status = Command::new(&executable)
        .status()
        .map_err(|error| at_path(&executable, &error))?;
    Ok(status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .map_or(ExitCode::FAILURE, ExitCode::from))
}

struct Artifact {
    destination: PathBuf,
    run_directory: Option<tempfile::TempDir>,
}

impl Artifact {
    fn private_path(&self) -> PathBuf {
        self.run_directory.as_ref().map_or_else(
            || self.destination.clone(),
            |directory| directory.path().join("cyst"),
        )
    }

    fn publish(&self) -> io::Result<()> {
        if let Some(directory) = &self.run_directory {
            let link = directory.path().join("publish");
            fs::hard_link(self.private_path(), &link)
                .and_then(|()| fs::rename(link, &self.destination))
                .map_err(|error| at_path(&self.destination, &error))?;
        }
        Ok(())
    }
}

fn build(path: &Path, color: bool, dump_mir: bool, run: bool) -> io::Result<Option<Artifact>> {
    let binary = manifest::load(path)?;
    let settings = Mode::Verify {
        integration: false,
        entry: binary.source.as_deref(),
    };
    let Some((verified, sources)) = check(path, color, settings)?.verified else {
        return Ok(None);
    };
    let selected = binary.source.as_ref().map(fs::canonicalize).transpose()?;
    let mut entries = definitions(&verified, SymbolKind::Rite).filter(|(_, def)| {
        if def.name != "main" {
            return false;
        }
        if let Some(entry) = &selected {
            fs::canonicalize(sources.name(def.span.file)).is_ok_and(|source| source == *entry)
        } else {
            true
        }
    });
    let Some((entry, definition)) = entries.next() else {
        eprintln!("ERROR [lesion: E906]\n  expected a rite named main");
        return Ok(None);
    };
    if let Some((_, conflicting)) = entries.next() {
        report_mir_error(
            &sources,
            color,
            "E906",
            conflicting.span,
            "more than one rite is named main".into(),
        );
        return Ok(None);
    }
    let Some(program) = lower(&verified, &sources, color) else {
        return Ok(None);
    };
    let destination = executable_path(path, binary.name.as_deref())?;
    let directory = root_path(path)
        .join("target/.necrosis")
        .join(destination.file_name().unwrap_or_default());
    let run_directory = run
        .then(|| tempfile::tempdir_in(root_path(path).join("target/debug")))
        .transpose()?;
    let artifact = Artifact {
        destination,
        run_directory,
    };
    let executable = artifact.private_path();
    let bindings = c_bindings(&verified);
    let c_sources: Vec<_> = binary.c_sources.iter().map(PathBuf::as_path).collect();
    let emission = if bindings.is_empty() && c_sources.is_empty() {
        necrosis_codegen::emit_incremental(&program, entry, &executable, &directory, &sources)
    } else {
        necrosis_codegen::emit_executable_with_c(
            &program,
            entry,
            &executable,
            Options::default(),
            &bindings,
            &c_sources,
        )
    };
    if let Err(error) = emission {
        report_codegen_error(&verified, &sources, color, definition.span, &error);
        return Ok(None);
    }
    artifact.publish()?;
    if dump_mir {
        write_dump(path, &program.to_dot())?;
    }
    Ok(Some(artifact))
}

pub(crate) fn cultures(path: &Path, color: bool, lib: bool) -> io::Result<bool> {
    let binary = manifest::load(path)?;
    let settings = Mode::Verify {
        integration: !lib,
        entry: binary.source.as_deref(),
    };
    let Some((verified, sources)) = check(path, color, settings)?.verified else {
        return Ok(false);
    };
    let entries: Vec<_> = definitions(&verified, SymbolKind::Culture).collect();
    if entries.is_empty() {
        println!("culture: 0 passed, 0 lesions");
        return Ok(true);
    }
    let Some(program) = lower(&verified, &sources, color) else {
        return Ok(false);
    };
    let bindings = c_bindings(&verified);
    let c_sources: Vec<_> = binary.c_sources.iter().map(PathBuf::as_path).collect();
    let directory = tempfile::tempdir()?;
    let mut passed = 0;
    let mut failed = 0;
    for (entry, definition) in entries {
        let executable = directory.path().join(entry.0.to_string());
        if let Err(error) = necrosis_codegen::emit_executable_with_c(
            &program,
            entry,
            &executable,
            Options::default(),
            &bindings,
            &c_sources,
        ) {
            report_codegen_error(&verified, &sources, color, definition.span, &error);
            failed += 1;
            continue;
        }
        let output = Command::new(&executable)
            .output()
            .map_err(|error| at_path(&executable, &error))?;
        if output.status.success() {
            passed += 1;
        } else {
            failed += 1;
            eprintln!("culture {} failed ({})", definition.name, output.status);
            io::stderr().write_all(&output.stdout)?;
            io::stderr().write_all(&output.stderr)?;
        }
    }
    let label = if failed == 1 { "lesion" } else { "lesions" };
    println!("culture: {passed} passed, {failed} {label}");
    Ok(failed == 0)
}

fn definitions(
    verified: &necrosis_check::VerifiedProgram,
    kind: SymbolKind,
) -> impl Iterator<Item = (SymbolId, &Definition)> {
    verified
        .resolved()
        .definitions
        .iter()
        .enumerate()
        .filter(move |(_, definition)| definition.kind == Some(kind))
        .map(|(index, definition)| (SymbolId(index), definition))
}

fn c_bindings(verified: &necrosis_check::VerifiedProgram) -> Vec<CBinding<'_>> {
    let mut bindings = Vec::new();
    for (_, parsed) in &verified.resolved().tomes {
        for item in &parsed.tome.items {
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            if let TomeItem::ExternC(rite) = node {
                let symbol = definitions(verified, SymbolKind::Rite)
                    .find(|(_, definition)| {
                        definition.span == item.span && definition.name == rite.name
                    })
                    .expect("verified C rite has a resolved declaration")
                    .0;
                bindings.push(CBinding {
                    rite: symbol,
                    name: &rite.name,
                    linkage: if rite.body.is_some() {
                        CLinkage::Export
                    } else {
                        CLinkage::Import
                    },
                });
            }
        }
    }
    bindings
}

fn lower(
    verified: &necrosis_check::VerifiedProgram,
    sources: &SourceMap,
    color: bool,
) -> Option<Program> {
    let program = match necrosis_ir::lower(verified) {
        Ok(program) => program,
        Err(error) => {
            report_mir_error(sources, color, "E904", error.span, error.message);
            return None;
        }
    };
    Some(program)
}

fn executable_path(path: &Path, configured_name: Option<&OsStr>) -> io::Result<PathBuf> {
    let absolute = fs::canonicalize(path).map_err(|error| at_path(path, &error))?;
    let name = if path.is_dir() {
        absolute.file_name()
    } else {
        path.file_stem()
    };
    let name = configured_name.or(name).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a project or source file name",
        )
    })?;
    let directory = root_path(path).join("target/debug");
    fs::create_dir_all(&directory).map_err(|error| at_path(&directory, &error))?;
    Ok(directory.join(name))
}

pub(super) fn root_path(path: &Path) -> &Path {
    if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(Path::new("."))
    }
}

fn report_mir_error(sources: &SourceMap, color: bool, code: &str, span: Span, message: String) {
    let lesion = Lesion {
        severity: Severity::Error,
        code: code.into(),
        span,
        message,
        cause: None,
        reckoning: Vec::new(),
        prognosis: None,
    };
    eprintln!("{}", Renderer { color }.render(sources, &[lesion]));
}

fn report_codegen_error(
    verified: &necrosis_check::VerifiedProgram,
    sources: &SourceMap,
    color: bool,
    fallback: Span,
    error: &CodegenError,
) {
    if let CodegenError::InvalidMir(problem) = error {
        report_mir_error(
            sources,
            color,
            "E905",
            problem.span,
            problem.message.clone(),
        );
        return;
    }
    let span = if let CodegenError::InvalidBinding { rite, .. } = error {
        verified
            .resolved()
            .definitions
            .get(rite.0)
            .map_or(fallback, |definition| definition.span)
    } else {
        fallback
    };
    report_mir_error(sources, color, "E906", span, error.to_string());
}

fn write_dump(path: &Path, graph: &str) -> io::Result<()> {
    let directory = root_path(path).join("target");
    fs::create_dir_all(&directory).map_err(|error| at_path(&directory, &error))?;
    let destination = directory.join("mir.dot");
    let mut file =
        tempfile::NamedTempFile::new_in(&directory).map_err(|error| at_path(&directory, &error))?;
    file.write_all(graph.as_bytes())
        .map_err(|error| at_path(&destination, &error))?;
    file.persist(&destination)
        .map_err(|error| at_path(&destination, &error.error))?;
    println!("MIR written to {}", destination.display());
    Ok(())
}
