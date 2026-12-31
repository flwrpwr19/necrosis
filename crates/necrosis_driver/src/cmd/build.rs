use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use necrosis_cache::Store;
use necrosis_codegen::own::{self, Kind, Tome};
use necrosis_codegen::{Backend, CBinding, CLinkage, CodegenError, Options, Target};
use necrosis_diags::{FileId, Lesion, Renderer, Severity, SourceMap, Span};
use necrosis_ir::Program;
use necrosis_resolve::{query::SymbolKind, Definition, SymbolId};
use necrosis_syntax::TomeItem;

use crate::cli::{NativeArgs, NativeBackend};

use super::{
    at_path,
    check::{check, Mode},
    manifest,
};

pub(crate) fn compile(
    path: &Path,
    native: &NativeArgs,
    color: bool,
    dump_mir: bool,
    wasm: bool,
) -> io::Result<bool> {
    let output = if wasm { Output::Wasm } else { Output::Native };
    if let Some(artifact) = build(path, native, color, dump_mir, output)? {
        println!("Built {}", artifact.destination.display());
        Ok(true)
    } else {
        Ok(false)
    }
}

pub(crate) fn mir(path: &Path, verify: bool, bin: Option<&str>, color: bool) -> io::Result<bool> {
    if verify {
        let input = fs::read_to_string(path).map_err(|error| at_path(path, &error))?;
        return match input.parse::<Program>() {
            Ok(_) => Ok(true),
            Err(error) => {
                eprintln!("{}: {error}", path.display());
                Ok(false)
            }
        };
    }

    let binary = manifest::load(path, bin, false)?;
    let settings = Mode::Verify {
        integration: false,
        test: false,
        link_c: false,
        entry: binary.source.as_deref(),
    };
    let checked = check(path, color, settings)?;
    let Some((verified, sources)) = checked.verified else {
        return Ok(false);
    };
    let Some(mut program) = lower(&verified, &sources, color) else {
        return Ok(false);
    };
    let exports: std::collections::BTreeSet<_> = c_bindings(&verified)
        .into_iter()
        .filter(|binding| binding.linkage == CLinkage::Export)
        .map(|binding| binding.rite.0)
        .collect();
    for function in &mut program.functions {
        function.c_export = exports.contains(&function.symbol.0);
    }
    if let Err(error) = program.verify_c_exports() {
        report_mir_error(&sources, color, "E906", error.span, error.message);
        return Ok(false);
    }
    write!(io::stdout().lock(), "{program}")?;
    Ok(true)
}

pub(crate) fn run(
    path: &Path,
    native: &NativeArgs,
    args: &[OsString],
    color: bool,
) -> io::Result<ExitCode> {
    native_settings(native)?;
    if let Some(target) = native.target {
        if Some(target) != Target::host() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "{} is a foreign target. Use build to generate the executable.",
                    target.triple()
                ),
            ));
        }
    }
    let Some(artifact) = build(path, native, color, false, Output::Run)? else {
        return Ok(ExitCode::FAILURE);
    };
    let executable = artifact.private_path();
    let status = Command::new(&executable)
        .args(args)
        .status()
        .map_err(|error| at_path(&executable, &error))?;
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        eprintln!("{} was stopped by a signal ({status})", path.display());
        // Shells report a signal the same way.
        return Ok(u8::try_from(128 + signal).map_or(ExitCode::FAILURE, ExitCode::from));
    }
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
    fn new(
        path: &Path,
        native: &NativeArgs,
        configured_name: Option<&OsStr>,
        is_run: bool,
    ) -> io::Result<Self> {
        let mut target = root_path(path).join("target");
        if let Some(triple) = native.target {
            target.push(triple.triple());
        }
        let profile = if native.release { "release" } else { "debug" };
        let output = target.join(profile);
        let destination = executable_path(path, configured_name, &output)?;
        let run_directory = is_run.then(|| tempfile::tempdir_in(&output)).transpose()?;
        Ok(Self {
            destination,
            run_directory,
        })
    }

    fn private_path(&self) -> PathBuf {
        self.run_directory.as_ref().map_or_else(
            || self.destination.clone(),
            |directory| directory.path().join("cyst"),
        )
    }

    fn publish(&self) -> io::Result<()> {
        if let Some(directory) = &self.run_directory {
            // A second file, not a hard link: Gatekeeper sometimes kills a new
            // program at launch when its file has two names.
            let copy = directory.path().join("publish");
            fs::copy(self.private_path(), &copy)
                .and_then(|_| fs::rename(copy, &self.destination))
                .map_err(|error| at_path(&self.destination, &error))?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Output {
    Native,
    Run,
    Wasm,
}

fn build(
    path: &Path,
    native: &NativeArgs,
    color: bool,
    dump_mir: bool,
    kind: Output,
) -> io::Result<Option<Artifact>> {
    let options = native_settings(native)?;
    let link_c = !matches!(kind, Output::Wasm);
    let binary = manifest::load(path, native.bin.as_deref(), link_c)?;
    let settings = Mode::Verify {
        integration: false,
        test: false,
        link_c,
        entry: binary.source.as_deref(),
    };
    let checked = check(path, color, settings)?;
    let Some((verified, sources)) = checked.verified else {
        return Ok(None);
    };
    let Some((entry, definition)) = main_entry(
        &verified,
        &sources,
        color,
        checked.project_file_count,
        binary.source.as_deref(),
    )?
    else {
        return Ok(None);
    };
    // Our own compiler lowers the program itself.
    let lowered = if native.is_own() && !dump_mir {
        None
    } else {
        let optimize = native.release || !link_c;
        let Some(program) = lower_build(&verified, &sources, color, optimize) else {
            return Ok(None);
        };
        if matches!(kind, Output::Wasm) {
            let destination = wasm_path(path, binary.name.as_deref())?;
            return emit_wasm(
                &program,
                entry,
                &sources,
                color,
                destination,
                dump_mir.then_some(path),
            );
        }
        Some(program)
    };
    let store = Store::open()?;
    let artifact = Artifact::new(
        path,
        native,
        binary.name.as_deref(),
        matches!(kind, Output::Run),
    )?;
    let executable = artifact.private_path();
    let bindings = c_bindings(&verified);
    let c_sources: Vec<_> = binary
        .c_sources
        .iter()
        .chain(&checked.dependency_c_sources)
        .map(PathBuf::as_path)
        .collect();
    let emission = if native.is_own() {
        let program = OwnProgram {
            tomes: own_tomes(&checked.kinds, &checked.module_names, &sources),
            entry: definition.span.file,
            bindings: &bindings,
            c_sources: &c_sources,
        };
        program.emit(&executable, native.release, store.as_ref())?
    } else {
        let program = lowered.as_ref().expect("the other backends need MIR");
        if bindings.is_empty() && c_sources.is_empty() {
            necrosis_codegen::emit_incremental_with_options(
                program,
                entry,
                &executable,
                store.as_ref(),
                &sources,
                options,
            )
        } else {
            necrosis_codegen::emit_executable_with_c(
                program,
                entry,
                &executable,
                options,
                &bindings,
                &c_sources,
                store.as_ref(),
            )
        }
    };
    if let Err(error) = emission {
        report_codegen_error(&verified, &sources, color, definition.span, &error);
        return Ok(None);
    }
    artifact.publish()?;
    if let Some(program) = lowered.filter(|_| dump_mir) {
        write_dump(path, &program.to_dot())?;
    }
    Ok(Some(artifact))
}

/// The tomes of a program in the order of their files.
fn own_tomes<'a>(kinds: &[Kind], modules: &'a [String], sources: &'a SourceMap) -> Vec<Tome<'a>> {
    let files = (0..).map(FileId);
    kinds
        .iter()
        .zip(modules)
        .zip(files)
        .map(|((&kind, module), file)| Tome {
            kind,
            module,
            text: sources.text(file),
        })
        .collect()
}

/// A checked program for our own compiler.
struct OwnProgram<'a> {
    tomes: Vec<Tome<'a>>,
    /// The file with the rite that starts the program.
    entry: FileId,
    bindings: &'a [CBinding<'a>],
    c_sources: &'a [&'a Path],
}

impl OwnProgram<'_> {
    /// The outer error is one of the compiler, the inner one of the program.
    fn emit(
        &self,
        destination: &Path,
        release: bool,
        store: Option<&Store>,
    ) -> io::Result<Result<(), CodegenError>> {
        // Our compiler leaves the names of rites that are in C to the linker, which would find
        // the private ones of the runtime.
        if let Some(binding) = self.bindings.iter().find(|binding| {
            binding.linkage == CLinkage::Import && binding.name.starts_with("necrosis_")
        }) {
            return Ok(Err(CodegenError::InvalidBinding {
                rite: binding.rite,
                reason: format!("reserved or invalid name `{}`", binding.name),
            }));
        }
        // The program starts with the first `main`, and other tomes may have one too.
        let mut order: Vec<_> = (0..self.tomes.len()).collect();
        order.sort_by_key(|&file| file != self.entry.0 as usize);
        let tomes: Vec<_> = order.iter().map(|&file| self.tomes[file]).collect();
        let compiler = own_compiler()?;
        let emission = own::emit(
            &compiler,
            &tomes,
            self.c_sources,
            destination,
            release,
            store,
        );
        match emission {
            // There is nothing wrong with the program.
            Err(error @ (CodegenError::Compiler { .. } | CodegenError::Io(_))) => {
                Err(io::Error::other(error))
            }
            Err(CodegenError::Refused {
                place: (tome, start, end),
                reason,
            }) => Ok(Err(CodegenError::Refused {
                place: (order[tome], start, end),
                reason,
            })),
            emission => Ok(emission),
        }
    }
}

/// `NECROSIS_OWN_COMPILER`, or `necrosis-own` beside this command.
fn own_compiler() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("NECROSIS_OWN_COMPILER").filter(|path| !path.is_empty()) {
        return Ok(path.into());
    }
    let command = fs::canonicalize(env::current_exe()?)?;
    Ok(command.with_file_name(format!("necrosis-own{}", env::consts::EXE_SUFFIX)))
}

fn main_entry<'a>(
    verified: &'a necrosis_check::VerifiedProgram,
    sources: &SourceMap,
    color: bool,
    project_file_count: usize,
    source: Option<&Path>,
) -> io::Result<Option<(SymbolId, &'a Definition)>> {
    let selected = source.map(fs::canonicalize).transpose()?;
    let mut entries = definitions(verified, SymbolKind::Rite).filter(|(_, def)| {
        if def.name != "main" || def.span.file.0 as usize >= project_file_count {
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
            sources,
            color,
            "E906",
            conflicting.span,
            "more than one rite is named main".into(),
        );
        return Ok(None);
    }
    Ok(Some((entry, definition)))
}

fn wasm_path(path: &Path, configured_name: Option<&OsStr>) -> io::Result<PathBuf> {
    let output = root_path(path).join("target/wasm");
    let mut name = executable_path(path, configured_name, &output)?.into_os_string();
    name.push(".wasm");
    Ok(name.into())
}

fn emit_wasm(
    program: &Program,
    entry: SymbolId,
    sources: &SourceMap,
    color: bool,
    destination: PathBuf,
    dump: Option<&Path>,
) -> io::Result<Option<Artifact>> {
    let bytes = match necrosis_codegen::emit_wasm(program, entry) {
        Ok(bytes) => bytes,
        Err(error) => {
            report_mir_error(sources, color, "E906", error.span, error.message);
            return Ok(None);
        }
    };
    let mut file = tempfile::NamedTempFile::new_in(
        destination.parent().expect("WebAssembly output directory"),
    )?;
    file.write_all(&bytes)?;
    file.persist(&destination).map_err(|error| error.error)?;
    if let Some(path) = dump {
        write_dump(path, &program.to_dot())?;
    }
    Ok(Some(Artifact {
        destination,
        run_directory: None,
    }))
}

fn native_settings(native: &NativeArgs) -> io::Result<Options> {
    if native.is_own()
        && native
            .target
            .is_some_and(|target| Some(target) != Target::host())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--backend own builds only for this computer",
        ));
    }
    let backend = match (native.backend, native.release) {
        (Some(NativeBackend::Llvm), true) => Backend::Llvm,
        (Some(NativeBackend::Llvm), false) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "--backend llvm requires --release",
            ));
        }
        _ => Backend::Cranelift,
    };
    Ok(Options {
        checked_arithmetic: !native.release,
        backend,
        target: native.target,
    })
}

pub(super) fn definitions(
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

pub(super) fn c_bindings(verified: &necrosis_check::VerifiedProgram) -> Vec<CBinding<'_>> {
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

fn lower_build(
    verified: &necrosis_check::VerifiedProgram,
    sources: &SourceMap,
    color: bool,
    optimize: bool,
) -> Option<Program> {
    let mut program = lower(verified, sources, color)?;
    if optimize {
        necrosis_ir::optimize_wrapping(&mut program);
    }
    Some(program)
}

pub(super) fn lower(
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

fn executable_path(
    path: &Path,
    configured_name: Option<&OsStr>,
    directory: &Path,
) -> io::Result<PathBuf> {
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
    fs::create_dir_all(directory).map_err(|error| at_path(directory, &error))?;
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

pub(super) fn report_codegen_error(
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
    let span = match error {
        CodegenError::InvalidBinding { rite, .. } => verified
            .resolved()
            .definitions
            .get(rite.0)
            .map_or(fallback, |definition| definition.span),
        CodegenError::Refused {
            place: (file, start, end),
            ..
        } => Span {
            file: FileId(u32::try_from(*file).expect("a file of the program")),
            start: *start,
            end: *end,
        },
        CodegenError::Unsupported { problem, .. } => problem.span,
        _ => fallback,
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
