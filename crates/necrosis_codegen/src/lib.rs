//! Native object emission and runtime linking for verified Necrosis MIR.

mod abi;
mod cache;
mod llvm;
mod native;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use necrosis_diags::{FileId, SourceMap};
use necrosis_ir::{Program, Scalar, VerifyError};
use necrosis_resolve::SymbolId;

const RUNTIME: &str = concat!(
    include_str!("runtime.c"),
    "\n",
    include_str!("runtime_collections.c"),
    "\n",
    include_str!(concat!(env!("OUT_DIR"), "/unicode.c")),
    "\n",
    include_str!("runtime_text.c"),
    "\n",
    include_str!("runtime_records.c")
);

/// Native object emitter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    #[default]
    Cranelift,
    Llvm,
}

/// Profile options for native code generation.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Report signed integer overflow as lesion E299.
    pub checked_arithmetic: bool,
    /// Object emitter for this build.
    pub backend: Backend,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            checked_arithmetic: true,
            backend: Backend::default(),
        }
    }
}

/// A failure to verify, compile, or link native code.
#[derive(Debug)]
pub enum CodegenError {
    InvalidMir(VerifyError),
    MissingEntry(SymbolId),
    InvalidEntry(String),
    InvalidBinding { rite: SymbolId, reason: String },
    UnsupportedTarget,
    Backend(String),
    Link(String),
    Io(io::Error),
}

impl fmt::Display for CodegenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMir(error) => write!(
                f,
                "invalid MIR for rite {}: {}",
                error.symbol.0, error.message
            ),
            Self::MissingEntry(entry) => write!(f, "native entry rite {} was not found", entry.0),
            Self::InvalidEntry(name) => write!(
                f,
                "entry rite `{name}` must take no arguments and return int, Result, or void"
            ),
            Self::UnsupportedTarget => {
                f.write_str("native compilation supports macOS ARM64 and Linux x64")
            }
            Self::InvalidBinding { reason, .. } => write!(f, "invalid native C binding: {reason}"),
            Self::Backend(error) => write!(f, "native code generation failed: {error}"),
            Self::Link(error) => write!(f, "native linking failed: {error}"),
            Self::Io(error) => write!(f, "native build I/O failed: {error}"),
        }
    }
}

impl std::error::Error for CodegenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for CodegenError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Build an executable for the current host using checked arithmetic.
///
/// # Errors
/// Reports invalid MIR, unsupported entry signatures or hosts, and build failures.
pub fn emit_executable(
    program: &Program,
    entry: SymbolId,
    destination: &Path,
) -> Result<(), CodegenError> {
    emit_executable_with_options(program, entry, destination, Options::default())
}

/// Build an executable for the current host with the requested arithmetic profile.
///
/// # Errors
/// Reports invalid MIR, unsupported entry signatures or hosts, and build failures.
pub fn emit_executable_with_options(
    program: &Program,
    entry: SymbolId,
    destination: &Path,
    options: Options,
) -> Result<(), CodegenError> {
    emit_executable_with_c(program, entry, destination, options, &[], &[])
}

/// Build an executable using the previously compiled object for each unchanged tome.
///
/// # Errors
/// Reports invalid MIR, unsupported entry signatures or hosts, and build failures.
///
/// # Panics
/// Panics if a function's file ID is absent from `sources`.
pub fn emit_incremental(
    program: &Program,
    entry: SymbolId,
    destination: &Path,
    directory: &Path,
    sources: &SourceMap,
) -> Result<(), CodegenError> {
    emit_incremental_with_options(
        program,
        entry,
        destination,
        directory,
        sources,
        Options::default(),
    )
}

/// Build with per-tome object caching and the requested arithmetic profile.
///
/// # Errors
/// Reports invalid MIR, unsupported entry signatures or hosts, and build failures.
///
/// # Panics
/// Panics if a function's file ID is absent from `sources`.
pub fn emit_incremental_with_options(
    program: &Program,
    entry: SymbolId,
    destination: &Path,
    directory: &Path,
    sources: &SourceMap,
    options: Options,
) -> Result<(), CodegenError> {
    let startup = verify_entry(program, entry)?;
    let (program, entry) = cache::canonicalize(program, entry, sources);
    let mut objects = cache::objects(&program, entry, options, directory, |file| {
        emit_object(&program, entry, options, &[], Some(file))
    })?;
    objects.push(cache::runtime(directory, startup, || {
        compile_runtime(directory, startup)
    })?);
    link(destination, &objects, None, &[])
}

/// Direction of a C ABI symbol binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CLinkage {
    /// Link the symbol from C using the given rite signature.
    Import,
    /// Export a generated rite as a C symbol.
    Export,
}

/// A C ABI name for a rite with an integer-only signature.
#[derive(Clone, Copy, Debug)]
pub struct CBinding<'a> {
    pub rite: SymbolId,
    pub name: &'a str,
    pub linkage: CLinkage,
}

/// Build an executable linking generated rites and C sources.
///
/// The MIR of an imported rite supplies its signature. Its body is skipped.
///
/// # Errors
/// Reports invalid MIR, unsupported entry or binding signatures, and build failures.
pub fn emit_executable_with_c(
    program: &Program,
    entry: SymbolId,
    destination: &Path,
    options: Options,
    bindings: &[CBinding<'_>],
    sources: &[&Path],
) -> Result<(), CodegenError> {
    let startup = verify_entry(program, entry)?;
    verify_bindings(program, entry, bindings)?;
    let object = emit_object(program, entry, options, bindings, None)?;
    link(destination, &[object], Some(startup), sources)
}

fn emit_object(
    program: &Program,
    entry: SymbolId,
    options: Options,
    bindings: &[CBinding<'_>],
    file: Option<FileId>,
) -> Result<Vec<u8>, CodegenError> {
    match options.backend {
        Backend::Cranelift => native::emit(program, entry, options, bindings, file),
        Backend::Llvm => llvm::emit(program, entry, options, bindings, file),
    }
}

fn verify_entry(program: &Program, entry: SymbolId) -> Result<&'static str, CodegenError> {
    if !cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64")
    )) {
        return Err(CodegenError::UnsupportedTarget);
    }
    program.verify().map_err(CodegenError::InvalidMir)?;
    let function = program
        .functions
        .iter()
        .find(|function| function.symbol == entry)
        .ok_or(CodegenError::MissingEntry(entry))?;
    if function.parameters != 0
        || !matches!(
            function.return_type,
            None | Some(Scalar::Int | Scalar::Result)
        )
    {
        return Err(CodegenError::InvalidEntry(function.name.clone()));
    }
    Ok(match function.return_type {
        Some(Scalar::Int) => {
            "int64_t necrosis_entry(void);\nint main(void) { uint8_t status = (uint8_t) necrosis_entry(); necrosis_rt_check_owners(); return status; }\n"
        }
        Some(Scalar::Result) => "const void *necrosis_entry(void);\nint main(void) { const void *result = necrosis_entry(); necrosis_rt_check_owners(); return necrosis_rt_result_status(result); }\n",
        _ => "void necrosis_entry(void);\nint main(void) { necrosis_entry(); necrosis_rt_check_owners(); return 0; }\n",
    })
}

fn verify_bindings(
    program: &Program,
    entry: SymbolId,
    bindings: &[CBinding<'_>],
) -> Result<(), CodegenError> {
    let mut names = BTreeSet::new();
    let mut rites = BTreeSet::new();
    for binding in bindings {
        let mut bytes = binding.name.bytes();
        let valid = bytes
            .next()
            .is_some_and(|byte| byte == b'_' || byte.is_ascii_alphabetic())
            && bytes.all(|byte| byte == b'_' || byte.is_ascii_alphanumeric());
        let fail = |reason| CodegenError::InvalidBinding {
            rite: binding.rite,
            reason,
        };
        if !valid
            || binding.name == "main"
            || binding.name.starts_with("necrosis_")
            || (binding.linkage == CLinkage::Export && runtime_symbol(binding.name))
        {
            return Err(fail(format!("reserved or invalid name `{}`", binding.name)));
        }
        if !names.insert(binding.name) || !rites.insert(binding.rite.0) {
            return Err(fail(format!("duplicate binding for `{}`", binding.name)));
        }
        let signature = program
            .functions
            .iter()
            .find(|function| function.symbol == binding.rite);
        let supported = signature.is_some_and(|function| {
            function.locals[..function.parameters]
                .iter()
                .all(|ty| *ty == Scalar::Int)
                && matches!(function.return_type, None | Some(Scalar::Int))
        });
        if binding.rite == entry || !supported {
            return Err(fail(format!(
                "`{}` must refer to a non-entry rite with integer parameters and an integer or void return",
                binding.name
            )));
        }
    }
    Ok(())
}

fn runtime_symbol(name: &str) -> bool {
    // Includes libc entry points used by runtime.c and by the C optimizer.
    name.starts_with('_')
        || matches!(
            name,
            "atexit"
                | "exit"
                | "fclose"
                | "ferror"
                | "fopen"
                | "fprintf"
                | "fputc"
                | "fputs"
                | "fread"
                | "free"
                | "fwrite"
                | "getchar"
                | "getenv"
                | "malloc"
                | "memchr"
                | "memcmp"
                | "memcpy"
                | "memmove"
                | "memset"
                | "printf"
                | "putc"
                | "putchar"
                | "puts"
                | "realloc"
                | "snprintf"
                | "stderr"
                | "stdin"
                | "stdout"
                | "strerror"
                | "strlen"
        )
}

fn link(
    destination: &Path,
    objects: &[Vec<u8>],
    startup: Option<&str>,
    sources: &[&Path],
) -> Result<(), CodegenError> {
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let build = tempfile::Builder::new()
        .prefix(".necrosis-link-")
        .tempdir_in(parent)?;
    let build_path = fs::canonicalize(build.path())?;
    let runtime = build_path.join("runtime.c");
    let executable = build_path.join("cyst");
    let mut object_paths = Vec::with_capacity(objects.len());
    for (index, bytes) in objects.iter().enumerate() {
        let path = build_path.join(format!("tome-{index}.o"));
        fs::write(&path, bytes)?;
        object_paths.push(path);
    }
    let sources = sources
        .iter()
        .map(fs::canonicalize)
        .collect::<Result<Vec<_>, _>>()?;

    let mut command = c_compiler();
    command.args(object_paths);
    if let Some(startup) = startup {
        fs::write(&runtime, format!("{RUNTIME}\n{startup}"))?;
        command
            .args(["-std=c11", "-O2"])
            .arg(&runtime)
            .args(sources);
    }
    invoke_c_compiler(command.arg("-o").arg(&executable))?;
    fs::rename(executable, destination)?;
    Ok(())
}

fn compile_runtime(directory: &Path, startup: &str) -> Result<Vec<u8>, CodegenError> {
    let build = tempfile::tempdir_in(directory)?;
    let build_path = fs::canonicalize(build.path())?;
    let source = build_path.join("runtime.c");
    let output = build_path.join("runtime.o");
    fs::write(&source, format!("{RUNTIME}\n{startup}"))?;
    invoke_c_compiler(
        c_compiler()
            .args(["-std=c11", "-O2", "-c"])
            .arg(source)
            .arg("-o")
            .arg(&output),
    )?;
    Ok(fs::read(output)?)
}

fn c_compiler() -> Command {
    Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()))
}

fn invoke_c_compiler(command: &mut Command) -> Result<(), CodegenError> {
    let result = command.output().map_err(|error| {
        CodegenError::Link(format!(
            "could not run {}: {error}",
            command.get_program().to_string_lossy()
        ))
    })?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(CodegenError::Link(format!(
            "{}: {}",
            result.status,
            stderr.trim()
        )));
    }
    Ok(())
}
