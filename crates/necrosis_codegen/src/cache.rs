mod identities;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::{env, fs};

use necrosis_cache::Store;
use necrosis_diags::FileId;
use necrosis_ir::{Callee, Function, InstructionKind, Program};
use necrosis_resolve::SymbolId;

use crate::{llvm, Backend, CodegenError, Options, Target};

pub(crate) use identities::canonicalize;

/// The object of each tome that the program needs. `compile` gets nothing but the tome,
/// so that nothing can reach an object that its key does not hold.
pub(crate) fn objects(
    program: &Program,
    entry: SymbolId,
    startup: &str,
    options: Options,
    store: Option<&Store>,
    mut compile: impl FnMut(&Program, FileId) -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<Vec<u8>>, CodegenError> {
    let cached = match store.zip(compiler_identity()) {
        Some((store, compiler)) => {
            let mut configuration = format!("tome {compiler} {options:?}");
            if options.backend == Backend::Llvm {
                // Every tome gets copies of the runtime, which the startup text is a part of.
                write!(configuration, " {} {startup:?}", llvm::identity()?)
                    .expect("writing to a String is infallible");
            }
            Some((store, configuration))
        }
        None => None,
    };
    let mut tomes = BTreeMap::<u32, Vec<&Function>>::new();
    for function in &program.functions {
        tomes
            .entry(function.span.file.0)
            .or_default()
            .push(function);
    }
    let linked = linked_tomes(program, entry, &tomes);
    let mut objects = Vec::with_capacity(linked.len());
    for id in tomes.into_keys() {
        let file = FileId(id);
        let place = cached.as_ref().map(|(store, configuration)| {
            let key = tome_key(configuration, program, file, entry, startup);
            (*store, key)
        });
        let object = cached_object(place, || compile(&tome(program, file), file))?;
        if linked.contains(&id) {
            objects.push(object);
        }
    }
    Ok(objects)
}

fn tome_key(
    configuration: &str,
    program: &Program,
    file: FileId,
    entry: SymbolId,
    startup: &str,
) -> String {
    let mut key = format!("{configuration}\n");
    for function in own(program, file) {
        write!(key, "{function}").expect("writing to a String is infallible");
    }
    key.push_str(&called_signatures(program, file));
    // The entry has a name of its own, which a tome that calls it needs too.
    if own(program, file)
        .chain(called(program, file).into_values())
        .any(|function| function.symbol == entry)
    {
        writeln!(key, "entry @{} {startup:?}", entry.0).expect("writing to a String is infallible");
    }
    key
}

fn own(program: &Program, file: FileId) -> impl Iterator<Item = &Function> {
    program
        .functions
        .iter()
        .filter(move |function| function.span.file == file)
}

/// The rites of other tomes that the tome `file` calls, by symbol.
fn called(program: &Program, file: FileId) -> BTreeMap<usize, &Function> {
    let targets: BTreeSet<_> = own(program, file)
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::Call {
                callee: Callee::Rite(target),
                ..
            } => Some(target.0),
            _ => None,
        })
        .collect();
    program
        .functions
        .iter()
        .filter(|function| function.span.file != file && targets.contains(&function.symbol.0))
        .map(|function| (function.symbol.0, function))
        .collect()
}

/// What the backends declare of the rites that `called` gives.
fn called_signatures(program: &Program, file: FileId) -> String {
    let mut text = String::new();
    for (symbol, function) in called(program, file) {
        let parameters: Vec<_> = function.locals[..function.parameters]
            .iter()
            .map(ToString::to_string)
            .collect();
        let result = function
            .return_type
            .map_or_else(|| "void".into(), |tissue| tissue.to_string());
        writeln!(text, "@{symbol}({}) -> {result}", parameters.join(", "))
            .expect("writing to a String is infallible");
    }
    text
}

/// The rites of the tome `file`, then the signatures of those that it calls in others.
fn tome(program: &Program, file: FileId) -> Program {
    let declared = called(program, file)
        .into_values()
        .map(|function| Function {
            name: String::new(),
            c_export: false,
            symbol: function.symbol,
            span: function.span,
            parameters: function.parameters,
            locals: function.locals[..function.parameters].to_vec(),
            temporaries: Vec::new(),
            return_type: function.return_type,
            blocks: Vec::new(),
        });
    Program {
        functions: own(program, file).cloned().chain(declared).collect(),
    }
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

/// The runtime that the system's C compiler makes.
pub(crate) fn runtime(
    store: Option<&Store>,
    startup: &str,
    target: Target,
    compiler: &OsStr,
    compile: impl FnOnce() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    let place = store.zip(compiler_identity()).map(|(store, identity)| {
        let tools = tools(compiler);
        let key = format!("runtime {identity} {target:?} {tools} {startup:?}\n");
        (store, key)
    });
    cached_object(place, compile)
}

/// The C part of the runtime for programs from our own compiler.
pub(crate) fn own_c_runtime(
    store: Option<&Store>,
    compiler: &OsStr,
    target: Target,
    compile: impl FnOnce() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    let place = store.zip(compiler_identity()).map(|(store, identity)| {
        let tools = tools(compiler);
        (store, format!("own-c {identity} {target:?} {tools}\n"))
    });
    cached_object(place, compile)
}

/// The part of the runtime that our own compiler makes. Nothing is kept from a compiler that
/// cannot be told from others.
pub(crate) fn own_runtime(
    store: Option<&Store>,
    compiler: &OsStr,
    target: Target,
    compile: impl FnOnce() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    let place = store
        .zip(compiler_identity())
        .and_then(|(store, identity)| {
            let stamp = executable_stamp(compiler)?;
            Some((store, format!("own {identity} {target:?} {stamp:?}\n")))
        });
    cached_object(place, compile)
}

/// The part `name` of the runtime that Clang makes for LLVM programs.
pub(crate) fn llvm_runtime(
    store: Option<&Store>,
    name: &str,
    startup: &str,
    target: Target,
    compile: &dyn Fn() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    let place = match store.zip(compiler_identity()) {
        Some((store, identity)) => {
            let clang = llvm::identity()?;
            let key = format!("llvm-runtime {name} {identity} {target:?} {clang} {startup:?}\n");
            Some((store, key))
        }
        None => None,
    };
    cached_object(place, compile)
}

/// The part of a key that says which C tools take part.
pub(crate) fn tools(compiler: &OsStr) -> String {
    let environment = [
        "CC",
        "PATH",
        "SDKROOT",
        "MACOSX_DEPLOYMENT_TARGET",
        "DEVELOPER_DIR",
        "CPATH",
        "C_INCLUDE_PATH",
    ]
    .map(env::var_os);
    let stamp = executable_stamp(compiler);
    #[cfg(target_os = "macos")]
    let stamp = {
        let is_apple = stamp
            .as_ref()
            .is_some_and(|(path, ..)| path.starts_with("/usr/bin"));
        (stamp, is_apple.then(apple_compilers))
    };
    format!("{compiler:?} {stamp:?} {environment:?}")
}

/// The compilers that `/usr/bin/cc` may start. It is a small program that stays the same when
/// they are updated, and which one it picks is its own affair, so this gives all.
#[cfg(target_os = "macos")]
fn apple_compilers() -> Vec<Stamp> {
    let folders = [
        "/var/db/xcode_select_link",
        "/Applications/Xcode.app/Contents/Developer",
        "/Library/Developer/CommandLineTools",
    ];
    env::var_os("DEVELOPER_DIR")
        .into_iter()
        .map(PathBuf::from)
        .chain(folders.map(PathBuf::from))
        .flat_map(|folder| compilers_in(&folder))
        .collect()
}

/// The command line tools have the compiler in `usr`, Xcode has it in a toolchain.
#[cfg(target_os = "macos")]
fn compilers_in(folder: &Path) -> Vec<Stamp> {
    ["", "Toolchains/XcodeDefault.xctoolchain"]
        .into_iter()
        .filter_map(|part| executable_stamp(folder.join(part).join("usr/bin/clang").as_os_str()))
        .collect()
}

/// The path, the time and the size of a program.
#[cfg(unix)]
type Stamp = (PathBuf, std::time::SystemTime, u64);

#[cfg(unix)]
fn executable_stamp(executable: &OsStr) -> Option<Stamp> {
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
fn executable_stamp(_: &OsStr) -> Option<()> {
    None
}

/// Which compiler this is, for the keys of what it stores. An update can put another one in the
/// place of its file while it runs, so the first call looks at the file and later calls give
/// what it found. A program that builds for longer than a moment calls this when it starts.
///
/// `None` if the running compiler cannot be told from others, so that nothing may be kept.
pub fn compiler_identity() -> Option<&'static str> {
    static IDENTITY: OnceLock<Option<String>> = OnceLock::new();
    IDENTITY
        .get_or_init(|| {
            let compiler = env::current_exe().ok()?;
            let metadata = fs::metadata(&compiler).ok()?;
            let modified = metadata.modified().ok()?;
            Some(format!("{compiler:?} {modified:?} {}", metadata.len()))
        })
        .as_deref()
}

/// What the store has under the key, or what `compile` gives, which the store then keeps.
fn cached_object(
    place: Option<(&Store, String)>,
    compile: impl FnOnce() -> Result<Vec<u8>, CodegenError>,
) -> Result<Vec<u8>, CodegenError> {
    let Some((store, key)) = place else {
        return compile();
    };
    if let Some(object) = store.get(key.as_bytes()) {
        return Ok(object);
    }
    let object = compile()?;
    store.put(key.as_bytes(), &object);
    Ok(object)
}

#[cfg(test)]
mod tests {
    use necrosis_diags::FileId;
    use necrosis_ir::Program;
    use necrosis_resolve::SymbolId;

    use super::{called_signatures, tome, tome_key};

    const LENGTH: &str = "rite 1 1 int 1:0:1
name length
locals str
temps
block
  return 3
end
";
    const OTHER: &str = "rite 2 0 void 1:0:1
name other
locals
temps
block
  return
end
";
    /// Calls `length` twice and `other` once.
    const CALLER: &str = "rite 0 0 void 0:0:1
name main
locals
temps str int int
block
  at 0:0:1 string 0 -616263
  at 0:0:1 call 1 @1 %0
  at 0:0:1 call 2 @1 %0
  at 0:0:1 call _ @2
  return
end
";
    /// A tome that calls only its own rite.
    const ALONE: &str = "rite 3 0 void 2:0:1
name alone
locals
temps
block
  at 2:0:1 call _ @4
  return
end
rite 4 0 void 2:0:1
name helper
locals
temps
block
  return
end
";

    fn program(rites: &[&str]) -> Program {
        format!("mir 1\n{}", rites.concat()).parse().unwrap()
    }

    #[test]
    fn the_key_holds_the_signatures_of_called_rites() {
        let once = CALLER.replace("  at 0:0:1 call _ @2\n", "");
        let program = program(&[&once, LENGTH, OTHER, ALONE]);
        let signatures = called_signatures(&program, FileId(0));
        assert_eq!(signatures, "@1(str) -> int\n");
        assert_eq!(called_signatures(&program, FileId(2)), "");
        let key = tome_key("", &program, FileId(0), SymbolId(3), "");
        assert!(key.contains(&signatures), "{key}");
    }

    #[test]
    fn the_entry_counts_only_in_its_own_tome() {
        let program = program(&[CALLER, LENGTH, OTHER, ALONE]);
        let key =
            |file, entry, startup| tome_key("", &program, FileId(file), SymbolId(entry), startup);
        assert_eq!(key(2, 0, "a"), key(2, 1, "b"));
        assert_ne!(key(2, 3, "a"), key(2, 4, "a"));
        assert_ne!(key(2, 3, "a"), key(2, 3, "b"));
    }

    #[test]
    fn a_tome_knows_when_it_calls_the_entry() {
        let program = program(&[CALLER, LENGTH, OTHER, ALONE]);
        let key = |entry| tome_key("", &program, FileId(0), SymbolId(entry), "");
        assert_ne!(key(2), key(3));
    }

    #[test]
    fn a_backend_sees_the_same_tome_in_programs_of_another_order() {
        let one = tome(&program(&[CALLER, LENGTH, OTHER, ALONE]), FileId(0));
        let two = tome(&program(&[ALONE, OTHER, LENGTH, CALLER]), FileId(0));
        assert_eq!(one, two);
        assert_eq!(one.functions.len(), 3);
        assert!(one.functions[1..].iter().all(|rite| rite.blocks.is_empty()));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_update_of_apples_compiler_changes_its_stamp() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        for part in ["usr/bin", "Toolchains/XcodeDefault.xctoolchain/usr/bin"] {
            let folder = tempfile::tempdir().unwrap();
            assert!(super::compilers_in(folder.path()).is_empty());
            let bin = folder.path().join(part);
            fs::create_dir_all(&bin).unwrap();
            fs::write(bin.join("clang"), "old").unwrap();
            fs::set_permissions(bin.join("clang"), fs::Permissions::from_mode(0o700)).unwrap();
            let old = super::compilers_in(folder.path());
            assert_eq!(old.len(), 1);
            fs::write(bin.join("clang"), "newer").unwrap();
            assert_ne!(super::compilers_in(folder.path()), old);
        }
    }
}
