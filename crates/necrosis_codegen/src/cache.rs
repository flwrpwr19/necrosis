use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::Path;
use std::{env, fs};

use necrosis_diags::FileId;
use necrosis_ir::{Callee, Function, InstructionKind, Program};
use necrosis_resolve::SymbolId;

use crate::{llvm, Backend, CodegenError, Options, Target};

pub(crate) use identities::canonicalize;

pub(crate) fn objects(
    program: &Program,
    entry: SymbolId,
    options: Options,
    directory: &Path,
    mut compile: impl FnMut(FileId) -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<Vec<u8>>, CodegenError> {
    let mut configuration = format!("{} {entry:?} {options:?}", compiler_identity()?);
    if options.backend == Backend::Llvm {
        configuration.push_str(&llvm::identity()?);
    }
    let mut tomes = BTreeMap::<u32, Vec<&Function>>::new();
    for function in &program.functions {
        tomes
            .entry(function.span.file.0)
            .or_default()
            .push(function);
    }
    let linked = linked_tomes(program, entry, &tomes);
    let mut objects = Vec::with_capacity(linked.len());
    for (id, functions) in tomes {
        let path = directory.join(format!("{id}.object"));
        let mut key = configuration.clone();
        key.push('\n');
        for function in functions {
            write!(key, "{function}").expect("writing to a String is infallible");
        }
        key.push('\0');
        let object = cached_object(&path, key.as_bytes(), || compile(FileId(id)))?;
        if linked.contains(&id) {
            objects.push(object);
        }
    }
    Ok(objects)
}

pub(crate) fn llvm_runtime(
    directory: &Path,
    name: &str,
    startup: &str,
    target: Target,
    compile: &dyn Fn() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    let key = format!(
        "{} {target:?} {} {startup:?}\0",
        compiler_identity()?,
        llvm::identity()?
    );
    cached_object(&directory.join(name), key.as_bytes(), compile)
}

fn linked_tomes(
    program: &Program,
    entry: SymbolId,
    tomes: &BTreeMap<u32, Vec<&Function>>,
) -> BTreeSet<u32> {
    let files: BTreeMap<_, _> = program
        .functions
        .iter()
        .map(|function| (function.symbol.0, function.span.file.0))
        .collect();
    let entry_file = files[&entry.0];
    let mut linked = BTreeSet::from([entry_file]);
    let mut pending = VecDeque::from([entry_file]);
    while let Some(file) = pending.pop_front() {
        // An object includes every rite in its tome. Even calls in an
        // unreachable rite may create relocations that the linker resolves.
        for instruction in tomes[&file]
            .iter()
            .flat_map(|function| &function.blocks)
            .flat_map(|block| &block.instructions)
        {
            if let InstructionKind::Call {
                callee: Callee::Rite(target),
                ..
            } = instruction.kind
            {
                let target_file = files[&target.0];
                if linked.insert(target_file) {
                    pending.push_back(target_file);
                }
            }
        }
    }
    linked
}

pub(crate) fn runtime(
    directory: &Path,
    startup: &str,
    target: Target,
    compiler: &std::ffi::OsStr,
    compile: impl FnOnce() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    let environment = [
        "CC",
        "PATH",
        "SDKROOT",
        "MACOSX_DEPLOYMENT_TARGET",
        "DEVELOPER_DIR",
    ];
    let values = environment.map(env::var_os);
    let stamp = executable_stamp(compiler);
    let key = format!(
        "{} {target:?} {compiler:?} {stamp:?} {values:?} {startup:?}\0",
        compiler_identity()?
    );
    cached_object(&directory.join("runtime.object"), key.as_bytes(), compile)
}

#[cfg(unix)]
pub(crate) fn executable_stamp(
    executable: &std::ffi::OsStr,
) -> Option<(std::path::PathBuf, std::time::SystemTime, u64)> {
    use std::os::unix::fs::PermissionsExt;

    let executable = Path::new(executable);
    let path = if executable.components().count() > 1 {
        executable.to_owned()
    } else {
        let search = std::env::var_os("PATH")?;
        std::env::split_paths(&search)
            .map(|dir| dir.join(executable))
            .find(|path| {
                fs::metadata(path)
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            })?
    };
    let path = fs::canonicalize(path).ok()?;
    let metadata = fs::metadata(&path).ok()?;
    Some((path, metadata.modified().ok()?, metadata.len()))
}

#[cfg(not(unix))]
pub(crate) fn executable_stamp(_: &std::ffi::OsStr) -> Option<()> {
    None
}

fn compiler_identity() -> io::Result<String> {
    let compiler = env::current_exe()?;
    let metadata = fs::metadata(&compiler)?;
    Ok(format!(
        "{:?} {:?} {}",
        compiler.as_os_str().as_encoded_bytes(),
        metadata.modified()?,
        metadata.len(),
    ))
}

fn cached_object(
    path: &Path,
    key: &[u8],
    compile: impl FnOnce() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    if let Some(object) = lookup(path, key)? {
        return Ok(object);
    }
    let object = compile()?;
    let directory = path
        .parent()
        .expect("cache entries have a parent directory");
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(key)?;
    file.write_all(&object)?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(object)
}

fn lookup(path: &Path, key: &[u8]) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(mut stored) if stored.starts_with(key) && stored.len() > key.len() => {
            stored.drain(..key.len());
            Ok(Some(stored))
        }
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
mod identities;
