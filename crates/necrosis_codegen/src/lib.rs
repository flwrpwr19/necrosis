//! Native object emission and runtime linking for verified Necrosis MIR.

mod abi;
#[cfg(test)]
mod bootstrap_runtime;
mod cache;
mod counting;
mod llvm;
mod llvm_runtime;
mod native;
mod placement;
mod wasm;

pub use wasm::{emit as emit_wasm, Error as WasmError};

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::Command;

use necrosis_diags::{FileId, SourceMap};
use necrosis_ir::{Program, Scalar, VerifyError};
use necrosis_resolve::SymbolId;

use llvm_runtime::{Copies, Runtime};

const RUNTIME: &str = concat!(
    include_str!("runtime.c"),
    "\n",
    include_str!("runtime_collections.c"),
    "\n",
    include_str!(concat!(env!("OUT_DIR"), "/unicode.c")),
    "\n",
    include_str!("runtime_text.c"),
    "\n",
    include_str!("runtime_records.c"),
    "\n",
    include_str!("runtime_objects.c")
);

/// Native object emitter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    #[default]
    Cranelift,
    Llvm,
}

/// Supported 64-bit native ABIs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    MacosArm64,
    LinuxX64,
}

impl Target {
    #[must_use]
    pub const fn host() -> Option<Self> {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Some(Self::MacosArm64)
        } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            Some(Self::LinuxX64)
        } else {
            None
        }
    }

    #[must_use]
    pub const fn triple(self) -> &'static str {
        match self {
            Self::MacosArm64 => "aarch64-apple-darwin",
            Self::LinuxX64 => "x86_64-unknown-linux-gnu",
        }
    }

    fn is_host(self) -> bool {
        Some(self) == Self::host()
    }
}

impl std::str::FromStr for Target {
    type Err = &'static str;

    fn from_str(triple: &str) -> Result<Self, Self::Err> {
        [Self::MacosArm64, Self::LinuxX64]
            .into_iter()
            .find(|target| target.triple() == triple)
            .ok_or("expected aarch64-apple-darwin or x86_64-unknown-linux-gnu")
    }
}

/// Profile options for native code generation.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Report signed integer overflow as lesion E299.
    pub checked_arithmetic: bool,
    /// Object emitter for this build.
    pub backend: Backend,
    /// Destination ABI. The host is used by default.
    pub target: Option<Target>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            checked_arithmetic: true,
            backend: Backend::default(),
            target: None,
        }
    }
}

impl Options {
    fn target(self) -> Result<Target, CodegenError> {
        let host = Target::host().ok_or(CodegenError::UnsupportedTarget)?;
        Ok(self.target.unwrap_or(host))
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
    let target = options.target()?;
    let compiler = c_compiler(target)?;
    let startup = verify_entry(program, entry)?;
    let (program, entry) = cache::canonicalize(program, entry, sources);
    fs::create_dir_all(directory)?;
    let mut runtime = llvm_runtime(options, startup, target, Some(directory))?;
    let linked = runtime.as_mut().and_then(|runtime| runtime.object.take());
    let mut objects = cache::objects(&program, entry, options, directory, |file| {
        let copies = runtime.as_ref().map(|runtime| &runtime.copies);
        emit_object(&program, entry, options, &[], copies, Some(file))
    })?;
    objects.push(match linked {
        Some(object) => object,
        None => cache::runtime(directory, startup, target, &compiler, || {
            compile_runtime(directory, startup, target, &compiler)
        })?,
    });
    link(destination, &objects, None, &[], target, &compiler)
}

fn llvm_runtime(
    options: Options,
    startup: &str,
    target: Target,
    directory: Option<&Path>,
) -> Result<Option<Runtime>, CodegenError> {
    (options.backend == Backend::Llvm)
        .then(|| Runtime::new(startup, target, directory))
        .transpose()
}

fn emit_object(
    program: &Program,
    entry: SymbolId,
    options: Options,
    bindings: &[CBinding<'_>],
    runtime: Option<&Copies>,
    file: Option<FileId>,
) -> Result<Vec<u8>, CodegenError> {
    match runtime {
        None => native::emit(program, entry, options, bindings, file),
        Some(runtime) => llvm::emit(program, entry, options, bindings, runtime, file),
    }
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
    let target = options.target()?;
    let compiler = c_compiler(target)?;
    let startup = verify_entry(program, entry)?;
    verify_bindings(program, entry, bindings)?;
    let (copies, runtime) = llvm_runtime(options, startup, target, None)?
        .map(|runtime| (runtime.copies, runtime.object))
        .unzip();
    let runtime = runtime.flatten();
    let object = emit_object(program, entry, options, bindings, copies.as_ref(), None)?;
    let startup = runtime.is_none().then_some(startup);
    let objects: Vec<_> = std::iter::once(object).chain(runtime).collect();
    link(destination, &objects, startup, sources, target, &compiler)
}

fn verify_entry(program: &Program, entry: SymbolId) -> Result<&'static str, CodegenError> {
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
            "int64_t necrosis_entry(void);\nint main(int argc, char **argv) { necrosis_rt_set_args(argc, argv); uint8_t status = (uint8_t) necrosis_entry(); necrosis_rt_check_owners(); necrosis_rt_check_live(); return status; }\n"
        }
        Some(Scalar::Result) => "const void *necrosis_entry(void);\nint main(int argc, char **argv) { necrosis_rt_set_args(argc, argv); const void *result = necrosis_entry(); necrosis_rt_check_owners(); int status = necrosis_rt_result_status(result); necrosis_rt_release(result); necrosis_rt_check_live(); return status; }\n",
        _ => "void necrosis_entry(void);\nint main(int argc, char **argv) { necrosis_rt_set_args(argc, argv); necrosis_entry(); necrosis_rt_check_owners(); necrosis_rt_check_live(); return 0; }\n",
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
            || (binding.linkage == CLinkage::Export
                && !necrosis_ir::valid_c_export_name(binding.name))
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

/// Link `objects` with C `sources`, and with the runtime if `startup` has its `main`.
fn link(
    destination: &Path,
    objects: &[Vec<u8>],
    startup: Option<&str>,
    sources: &[&Path],
    target: Target,
    compiler: &std::ffi::OsStr,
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

    let mut command = Command::new(compiler);
    command.args(object_paths).args(["-std=c11", "-O2"]);
    if let Some(startup) = startup {
        fs::write(&runtime, format!("{RUNTIME}\n{startup}"))?;
        command.arg(&runtime);
    }
    invoke_c_compiler(command.args(sources).arg("-lm").arg("-o").arg(&executable))?;
    if !target.is_host() {
        validate_executable(&executable, target)?;
    }
    fs::rename(executable, destination)?;
    Ok(())
}

fn compile_runtime(
    directory: &Path,
    startup: &str,
    target: Target,
    compiler: &std::ffi::OsStr,
) -> Result<Vec<u8>, CodegenError> {
    let build = tempfile::tempdir_in(directory)?;
    let build_path = fs::canonicalize(build.path())?;
    let source = build_path.join("runtime.c");
    let output = build_path.join("runtime.o");
    fs::write(&source, format!("{RUNTIME}\n{startup}"))?;
    invoke_c_compiler(
        Command::new(compiler)
            .args(["-std=c11", "-O2", "-c"])
            .arg(source)
            .arg("-o")
            .arg(&output),
    )?;
    let object = fs::read(output)?;
    if !target.is_host() && !matches_native_header(&object, target, false) {
        return Err(CodegenError::Link(format!(
            "the C compiler driver did not produce a {} runtime object",
            target.triple()
        )));
    }
    Ok(object)
}

fn c_compiler(target: Target) -> Result<std::ffi::OsString, CodegenError> {
    if target.is_host() {
        return Ok(std::env::var_os("CC").unwrap_or_else(|| "cc".into()));
    }
    std::env::var_os("NECROSIS_TARGET_CC")
        .filter(|compiler| !compiler.is_empty())
        .ok_or_else(|| {
            CodegenError::Link(format!(
                "set NECROSIS_TARGET_CC to a C compiler driver for {}",
                target.triple()
            ))
        })
}

fn validate_executable(executable: &Path, target: Target) -> Result<(), CodegenError> {
    let mut header = [0; 20];
    let valid = fs::File::open(executable)?.read_exact(&mut header).is_ok()
        && matches_native_header(&header, target, true);
    if valid {
        Ok(())
    } else {
        Err(CodegenError::Link(format!(
            "the C compiler driver did not produce a {} executable",
            target.triple()
        )))
    }
}

fn matches_native_header(header: &[u8], target: Target, executable: bool) -> bool {
    if header.len() < 20 {
        return false;
    }
    match target {
        Target::MacosArm64 => {
            let file_type = if executable { 2 } else { 1 };
            header[..8] == [0xcf, 0xfa, 0xed, 0xfe, 12, 0, 0, 1]
                && header[12..16] == [file_type, 0, 0, 0]
        }
        Target::LinuxX64 => {
            let file_type = if executable {
                matches!(header[16..18], [2 | 3, 0])
            } else {
                header[16..18] == [1, 0]
            };
            header[..6] == *b"\x7fELF\x02\x01" && file_type && header[18..20] == [62, 0]
        }
    }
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
