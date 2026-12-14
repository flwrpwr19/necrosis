use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::Path;
use std::{env, fs};

use necrosis_diags::FileId;
use necrosis_ir::{Callee, Function, InstructionKind, Program};
use necrosis_resolve::SymbolId;

use crate::{llvm, Backend, CodegenError, Options};

pub(crate) use identities::canonicalize;

pub(crate) fn objects(
    program: &Program,
    entry: SymbolId,
    options: Options,
    directory: &Path,
    mut compile: impl FnMut(FileId) -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<Vec<u8>>, CodegenError> {
    fs::create_dir_all(directory)?;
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
    let key = format!("{} {values:?} {startup:?}\0", compiler_identity()?);
    cached_object(&directory.join("runtime.object"), key.as_bytes(), compile)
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
