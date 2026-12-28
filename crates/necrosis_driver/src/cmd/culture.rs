use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use necrosis_resolve::query::SymbolKind;

use super::{at_path, build, check, manifest};
use crate::cli::CultureArgs;

#[derive(Default)]
struct Suite {
    cases: Vec<Case>,
}

struct Case {
    module: String,
    name: String,
    elapsed: Duration,
    failure: Option<String>,
}

pub(crate) fn run(args: &CultureArgs, color: bool) -> io::Result<bool> {
    let start = Instant::now();
    let mut suite = Suite::default();
    let result = collect(args, color, &mut suite);
    if let Some(report) = &args.junit {
        let error = result.as_ref().err().map(ToString::to_string);
        suite.write(report, start.elapsed(), error.as_deref())?;
    }
    match result {
        Err(RunError::Diagnosed(_)) => Ok(false),
        Err(RunError::Io(error)) => Err(error),
        Ok(()) if args.list => Ok(true),
        Ok(()) => {
            let failed = suite
                .cases
                .iter()
                .filter(|case| case.failure.is_some())
                .count();
            let passed = suite.cases.len() - failed;
            let label = if failed == 1 { "lesion" } else { "lesions" };
            println!("culture: {passed} passed, {failed} {label}");
            Ok(failed == 0)
        }
    }
}

enum RunError {
    Diagnosed(&'static str),
    Io(io::Error),
}

impl From<io::Error> for RunError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Diagnosed(stage) => f.write_str(stage),
            Self::Io(error) => error.fmt(f),
        }
    }
}

fn collect(args: &CultureArgs, color: bool, suite: &mut Suite) -> Result<(), RunError> {
    let root = &args.path;
    let binary = manifest::load(root, None, true)?;
    let mode = check::Mode::Verify {
        integration: !args.lib,
        test: true,
        link_c: true,
        entry: binary.source.as_deref(),
    };
    let checked = check::check(root, color, mode)?;
    let (verified, sources) = checked.verified.ok_or(RunError::Diagnosed(
        "project verification failed; see compiler diagnostics",
    ))?;
    let mut entries = Vec::new();
    for (entry, def) in build::definitions(&verified, SymbolKind::Culture) {
        if def.span.file.0 as usize >= checked.project_file_count {
            continue;
        }
        let module = checked.module_names[def.span.file.0 as usize].clone();
        let name = format!("{module}::{}", def.name);
        if args.filter.as_ref().map_or(true, |filter| {
            if args.exact {
                name == *filter
            } else {
                name.contains(filter)
            }
        }) {
            entries.push((name, module, entry, def));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    if args.list || entries.is_empty() {
        for (name, ..) in entries {
            println!("{name}");
        }
        return Ok(());
    }
    let program = build::lower(&verified, &sources, color).ok_or(RunError::Diagnosed(
        "MIR lowering failed; see compiler diagnostics",
    ))?;
    let bindings = build::c_bindings(&verified);
    let c_sources: Vec<_> = binary
        .c_sources
        .iter()
        .chain(&checked.dependency_c_sources)
        .map(std::path::PathBuf::as_path)
        .collect();
    let directory = tempfile::tempdir()?;
    let store = necrosis_cache::Store::open()?;
    for (name, module, entry, def) in entries {
        let start = Instant::now();
        let executable = directory.path().join(entry.0.to_string());
        let failure = match necrosis_codegen::emit_executable_with_c(
            &program,
            entry,
            &executable,
            necrosis_codegen::Options::default(),
            &bindings,
            &c_sources,
            store.as_ref(),
        ) {
            Ok(()) => {
                let mut command = Command::new(&executable);
                let fixtures = args.fixtures.as_deref().map(fixture_copy).transpose()?;
                if let Some(dir) = &fixtures {
                    command.current_dir(dir.path());
                }
                let output = command
                    .output()
                    .map_err(|error| at_path(&executable, &error))?;
                if output.status.success() {
                    None
                } else {
                    let status = output.status;
                    eprintln!("culture {} failed ({status}) [{name}]", def.name);
                    io::stderr().write_all(&output.stdout)?;
                    io::stderr().write_all(&output.stderr)?;
                    Some(format!(
                        "{status}\n{}{}",
                        String::from_utf8_lossy(&output.stdout),
                        String::from_utf8_lossy(&output.stderr)
                    ))
                }
            }
            Err(error) => {
                build::report_codegen_error(&verified, &sources, color, def.span, &error);
                Some(error.to_string())
            }
        };
        let elapsed = start.elapsed();
        if args.timings {
            eprintln!("{name}  {:.3} ms", elapsed.as_secs_f64() * 1_000.0);
        }
        suite.cases.push(Case {
            module,
            name: def.name.clone(),
            elapsed,
            failure,
        });
    }
    Ok(())
}

fn fixture_copy(source: &Path) -> io::Result<tempfile::TempDir> {
    let source = fs::canonicalize(source).map_err(|error| at_path(source, &error))?;
    let copy = tempfile::tempdir()?;
    if fs::canonicalize(copy.path())?.starts_with(&source) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "fixtures must not contain the temporary directory",
        ));
    }
    let mut pending = vec![(source, copy.path().to_owned())];
    while let Some((source, target)) = pending.pop() {
        for entry in fs::read_dir(&source).map_err(|error| at_path(&source, &error))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            let dest = target.join(entry.file_name());
            if kind.is_dir() {
                fs::create_dir(&dest)?;
                pending.push((path, dest));
            } else if kind.is_file() {
                fs::copy(&path, dest).map_err(|error| at_path(&path, &error))?;
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "{}: expected a regular fixture file or directory",
                        path.display()
                    ),
                ));
            }
        }
    }
    Ok(copy)
}

impl Suite {
    fn write(&self, path: &Path, elapsed: Duration, error: Option<&str>) -> io::Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(dir).map_err(|e| at_path(dir, &e))?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        let errors = usize::from(error.is_some());
        let tests = self.cases.len() + errors;
        let failures = self.cases.iter().filter(|c| c.failure.is_some()).count();
        writeln!(file, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>")?;
        writeln!(file, "<testsuite name=\"culture\" tests=\"{tests}\" failures=\"{failures}\" errors=\"{errors}\" time=\"{:.6}\">", elapsed.as_secs_f64())?;
        for case in &self.cases {
            write!(
                file,
                "  <testcase classname=\"{}\" name=\"{}\" time=\"{:.6}\"",
                xml(&case.module),
                xml(&case.name),
                case.elapsed.as_secs_f64()
            )?;
            if let Some(reason) = &case.failure {
                writeln!(
                    file,
                    "><failure message=\"culture failed\">{}</failure></testcase>",
                    xml(reason)
                )?;
            } else {
                writeln!(file, "/>")?;
            }
        }
        if let Some(reason) = error {
            writeln!(file, "  <testcase classname=\"necrosis\" name=\"test runner\"><error message=\"runner error\">{}</error></testcase>", xml(reason))?;
        }
        writeln!(file, "</testsuite>")?;
        file.persist(path).map_err(|e| at_path(path, &e.error))?;
        Ok(())
    }
}

fn xml(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if c < ' ' || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push('\u{fffd}'),
            c => out.push(c),
        }
    }
    out
}
