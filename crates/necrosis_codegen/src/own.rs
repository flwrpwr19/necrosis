//! Programs whose machine code comes from our own compiler, which is in Necrosis.
//!
//! The runtime is partly in Necrosis too, and takes the place of the same rites in C. Its
//! sources are a part of the driver, so that they always fit the rest of the runtime.

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use necrosis_cache::Store;

use crate::{cache, CodegenError, Target, RUNTIME};

/// What the runtime in C needs of the one in Necrosis.
const ACCESS: &str = include_str!("../../../runtime/access.c");

macro_rules! tomes {
    ($kind:ident, $folder:literal, $($name:literal)*) => {
        &[$(Tome {
            kind: Kind::$kind,
            module: $name,
            text: include_str!(concat!("../../../", $folder, "/", $name, ".nc")),
        }),*]
    };
}

/// The tomes of the runtime that are the same for each target.
const COMMON_TOMES: &[Tome<'_>] = tomes!(
    Tome, "runtime/src",
    "blocks" "buffers" "counts" "files" "floats" "lesions" "maps" "memory" "objects" "output" "owners" "queues"
    "regions" "scalars" "texts" "unicode" "values" "vectors"
);

/// The tomes for one target each, with the names of their files. See `runtime_tomes`.
const SYSTEM_TOMES: &[Tome<'_>] = tomes!(Tome, "runtime/src", "system_linux" "system_macos");

/// The standard library for the runtime. A project may have tomes in the place of some, so
/// those of the program would not do.
const LIBRARY: &[Tome<'_>] = tomes!(
    Std, "crates/necrosis_driver/stdlib",
    "collections" "env" "fmt" "io" "iter" "option" "result" "str" "theme"
);

/// The tomes whose rites the C runtime leaves out with `NECROSIS_OWN_MEMORY`.
const MEMORY_TOMES: [&str; 2] = ["blocks", "counts"];

/// Where a tome belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The project itself.
    Tome,
    /// The standard library.
    Std,
    /// A package that the project uses.
    Package,
}

impl Kind {
    const fn word(self) -> &'static str {
        match self {
            Self::Tome => "tome",
            Self::Std => "std",
            Self::Package => "package",
        }
    }
}

/// The source of one module. Our compiler gets the names of the library without `std::`.
#[derive(Clone, Copy, Debug)]
pub struct Tome<'a> {
    pub kind: Kind,
    pub module: &'a str,
    pub text: &'a str,
}

/// Build an executable for this computer with the compiler at `compiler`.
///
/// It starts with the first rite `main`, so the tome that has the right one must come first.
/// The caller has checked the tomes. Only the runtime comes from `store`.
///
/// # Errors
/// Reports a compiler that does not work, a program that it refuses, and build failures.
pub fn emit(
    compiler: &Path,
    tomes: &[Tome<'_>],
    c_sources: &[&Path],
    destination: &Path,
    release: bool,
    store: Option<&Store>,
) -> Result<(), CodegenError> {
    let target = Target::host().ok_or(CodegenError::UnsupportedTarget)?;
    let c_compiler = crate::c_compiler(target)?;
    // A compiler that does not work shows here, as nothing in the runtime can be refused.
    let runtime = cache::own_runtime(store, compiler.as_os_str(), target, || {
        runtime_object(compiler, target)
    })?;
    let c_runtime = cache::own_c_runtime(store, &c_compiler, target, || {
        c_runtime_object(&c_compiler, target)
    })?;
    let runtime = [c_runtime, runtime];
    let mode = release.then_some("--release");
    // A `CC` that is set may add something to the program when it links.
    let is_linked_by_us = target == Target::MacosArm64
        && c_sources.is_empty()
        && crate::chosen_c_compiler().is_none();
    let built = if is_linked_by_us {
        linked_program(compiler, tomes, mode, target, &runtime, destination)?
    } else {
        compile(compiler, tomes, mode, target, None)?
    };
    let object = match built {
        Compiled::Program => return Ok(()),
        Compiled::Object(object) => object,
        // The caller has checked the program, so that a refusal has a place in it.
        Compiled::Refused(reason) => {
            return Err(refusal(&reason, tomes.len()).unwrap_or_else(|| {
                let problem =
                    format!("it does not take a program that is free of lesions: {reason}");
                unusable(compiler, problem)
            }))
        }
    };
    let [c_runtime, runtime] = runtime;
    let objects = [object, c_runtime, runtime];
    crate::link(destination, &objects, c_sources, target, &c_compiler)
}

/// Have our compiler link the program too, and put it in its place. The object is for the C
/// compiler to link, if our linker does not know something in it or in the runtime.
fn linked_program(
    compiler: &Path,
    tomes: &[Tome<'_>],
    mode: Option<&str>,
    target: Target,
    runtime: &[Vec<u8>],
    destination: &Path,
) -> Result<Compiled, CodegenError> {
    let (folder, objects) = crate::link_folder(destination, runtime)?;
    // Always a new file: macOS ends a program whose file was written again after a start.
    let program = folder.path().join("cyst");
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o777);
    options.write(true).create_new(true).open(&program)?;
    let link = Link {
        program: &program,
        destination,
        objects: &objects,
    };
    let built = compile(compiler, tomes, mode, target, Some(&link))?;
    if matches!(built, Compiled::Program) {
        fs::rename(&program, destination)?;
    }
    Ok(built)
}

/// The tomes of the runtime for a target. The one for the system has the same name in each.
fn runtime_tomes(target: Target) -> Vec<Tome<'static>> {
    let file = match target {
        Target::LinuxX64 => "system_linux",
        Target::MacosArm64 => "system_macos",
    };
    let system = SYSTEM_TOMES
        .iter()
        .filter(|tome| tome.module == file)
        .map(|tome| Tome {
            module: "system",
            ..*tome
        });
    COMMON_TOMES.iter().copied().chain(system).collect()
}

/// Stands for the sources of the runtime. Our compiler knows how the runtime lays out its
/// values, so it holds this too, as `RUNTIME_SOURCES`, and refuses to work for another one.
/// The tomes of every system are in it, as one compiler makes programs for all of them.
fn runtime_sources() -> String {
    let mut tomes = [COMMON_TOMES, SYSTEM_TOMES].concat();
    tomes.sort_unstable_by_key(|tome| tome.module);
    let tomes = tomes.iter().flat_map(|tome| [tome.module, tome.text]);
    let parts: Vec<_> = tomes.chain([RUNTIME, ACCESS]).collect();
    format!("{:016x}", fingerprint(&parts))
}

/// FNV-1a with 64 bits, over the length of each part and then its text. The hash of the
/// standard library may be another one in each version of Rust.
fn fingerprint(parts: &[&str]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        let length = (part.len() as u64).to_le_bytes();
        for byte in length.iter().chain(part.as_bytes()) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

fn c_runtime_object(c_compiler: &OsStr, target: Target) -> Result<Vec<u8>, CodegenError> {
    let mut flags = vec!["-DNECROSIS_OWN_MEMORY".to_owned()];
    flags.push("-Dexit=necrosis_rt_c_exit".to_owned());
    let renamed = replaced_rites(target);
    flags.extend(renamed.map(|name| format!("-Dnecrosis_rt_{name}=necrosis_rt_c_{name}")));
    crate::compile_runtime(ACCESS, &flags, target, c_compiler)
}

/// The rites of the C runtime that the tomes have too. Those in C get other names.
fn replaced_rites(target: Target) -> impl Iterator<Item = &'static str> {
    runtime_tomes(target)
        .into_iter()
        .filter(|tome| !MEMORY_TOMES.contains(&tome.module))
        .flat_map(|tome| tome.text.lines())
        .filter_map(|line| {
            line.strip_prefix("expose ")
                .unwrap_or(line)
                .strip_prefix("extern \"C\" rite necrosis_rt_")?
                .strip_suffix('{')?
                .split_once('(')
                .map(|(name, _)| name)
        })
}

fn runtime_object(compiler: &Path, target: Target) -> Result<Vec<u8>, CodegenError> {
    let tomes = [&runtime_tomes(target), LIBRARY].concat();
    match compile(compiler, &tomes, Some("--runtime"), target, None)? {
        Compiled::Object(object) => Ok(object),
        Compiled::Program => unreachable!("nothing asked for a program"),
        Compiled::Refused(reason) => Err(unusable(
            compiler,
            format!("it does not compile the runtime of this command: {reason}"),
        )),
    }
}

/// What our compiler needs to link a program: the file for it, and the other objects. The
/// file gets to `destination` later, which is the name that the user knows.
struct Link<'a> {
    program: &'a Path,
    destination: &'a Path,
    objects: &'a [PathBuf],
}

enum Compiled {
    /// The program is linked, and in the file that is for it.
    Program,
    Object(Vec<u8>),
    Refused(String),
}

fn compile(
    compiler: &Path,
    tomes: &[Tome<'_>],
    mode: Option<&str>,
    target: Target,
    link: Option<&Link<'_>>,
) -> Result<Compiled, CodegenError> {
    let folder = tempfile::tempdir()?;
    let mut manifest = String::from("project program\n");
    for (index, tome) in tomes.iter().enumerate() {
        let path = folder.path().join(format!("{index}.nc"));
        fs::write(&path, tome.text)?;
        let path = path.to_str().ok_or_else(|| {
            CodegenError::Backend(format!("{} is not UTF-8", folder.path().display()))
        })?;
        let name = tome.module.strip_prefix("std::");
        let name = name.filter(|_| tome.kind == Kind::Std);
        // A name ends at the first space. It comes from files, so it has no slash of its own.
        let name = name.unwrap_or(tome.module).replace([' ', '\n'], "/");
        writeln!(manifest, "{} {name} {path}", tome.kind.word())
            .expect("writing to a String is infallible");
    }
    let list = folder.path().join("manifest");
    fs::write(&list, manifest)?;
    let written = match link {
        Some(link) => link.program.to_owned(),
        None => folder.path().join("program.o"),
    };
    let objects = link.iter().flat_map(|link| link.objects);
    let output = Command::new(compiler)
        .arg("native")
        .args([&list, &written])
        .args(objects.flat_map(|object| [OsStr::new("--link"), object.as_os_str()]))
        .args(["--target", target.triple()])
        .args(["--fits", &runtime_sources()])
        .args(mode)
        .output()
        .map_err(|error| unusable(compiler, format!("it could not be run: {error}")))?;
    let said = said(&output);
    if output.status.code() == Some(1) && !said.is_empty() {
        return Ok(Compiled::Refused(said));
    }
    // It answers so to another runtime, and to an option that it does not know.
    if output.status.code() == Some(2) {
        let problem = format!("it does not fit this `necrosis`: {said}");
        return Err(unusable(compiler, problem));
    }
    if output.status.code() == Some(4) {
        let path = link.map_or(written.as_path(), |link| link.destination);
        let problem = format!("cannot write {}: {said}", path.display());
        return Err(io::Error::other(problem).into());
    }
    // It has written the object of the program, as it cannot link that with the others.
    let is_unlinked = link.is_some() && output.status.code() == Some(3);
    if !output.status.success() && !is_unlinked {
        let problem = format!("it ended with {}: {said}", output.status);
        return Err(unusable(compiler, problem));
    }
    let is_object = link.is_none() || is_unlinked;
    match fs::read(written) {
        Ok(bytes) if crate::matches_native_header(&bytes, target, !is_object) => Ok(if is_object {
            Compiled::Object(bytes)
        } else {
            Compiled::Program
        }),
        _ => {
            let file = if is_object { "object file" } else { "program" };
            Err(unusable(compiler, format!("it wrote no {file}")))
        }
    }
}

/// The reason, which is on stderr, and then the lesions.
fn said(output: &Output) -> String {
    let reason = String::from_utf8_lossy(&output.stderr);
    let lesions = String::from_utf8_lossy(&output.stdout);
    let text = format!("{}\n{}", reason.trim(), lesions.trim());
    text.trim().to_owned()
}

fn unusable(compiler: &Path, problem: String) -> CodegenError {
    CodegenError::Compiler {
        path: compiler.to_owned(),
        problem,
    }
}

/// What our compiler does not support, or `None` if it gives no place. It writes that as the
/// number of a tome with a start and an end.
fn refusal(said: &str, tomes: usize) -> Option<CodegenError> {
    let surface = said.strip_prefix("no native code: refused ");
    let text = surface
        .or_else(|| said.strip_prefix("E904 "))
        .unwrap_or(said);
    let mut parts = text.splitn(4, [' ', ':', '\n']);
    let tome = parts.next()?.parse().ok().filter(|tome| *tome < tomes)?;
    let start = parts.next()?.parse().ok()?;
    let end = parts.next()?.parse().ok()?;
    let reason = if surface.is_some() {
        "native code does not support surfaces and design tokens"
    } else {
        parts.next()?.trim()
    };
    Some(CodegenError::Refused {
        place: (tome, start, end),
        reason: reason.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use super::{
        fingerprint, refusal, replaced_rites, runtime_sources, runtime_tomes, Tome, COMMON_TOMES,
        LIBRARY, MEMORY_TOMES, SYSTEM_TOMES,
    };
    use crate::{CodegenError, Target};

    const TARGETS: [Target; 2] = [Target::MacosArm64, Target::LinuxX64];

    fn assert_holds(tomes: &[Tome<'_>], folder: &str, others: &[&str]) {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(folder);
        let files: BTreeSet<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        let names = tomes.iter().map(|tome| tome.module).chain(others.to_vec());
        let held: BTreeSet<_> = names.map(|name| format!("{name}.nc")).collect();
        assert_eq!(held, files);
    }

    #[test]
    fn the_driver_holds_every_tome_of_the_runtime() {
        let tomes = [COMMON_TOMES, SYSTEM_TOMES].concat();
        assert_holds(&tomes, "runtime/src", &[]);
        // Nothing gets this one without a graft of it.
        assert_holds(LIBRARY, "crates/necrosis_driver/stdlib", &["anatomy"]);
    }

    #[test]
    fn each_target_has_the_tome_for_its_system() {
        for (target, names) in TARGETS.into_iter().zip([
            [
                "__error",
                "__poll_nocancel",
                "__write_nocancel",
                "__read_nocancel",
                "__open_nocancel",
                "__close_nocancel",
                "__lseek",
            ],
            [
                "__errno_location",
                "__poll",
                "__write",
                "__read",
                "__open",
                "__close",
                "__lseek",
            ],
        ]) {
            let tomes = runtime_tomes(target);
            assert_eq!(tomes.len(), COMMON_TOMES.len() + 1);
            let system = tomes.iter().find(|tome| tome.module == "system").unwrap();
            for name in names {
                assert!(system.text.contains(&format!("rite {name}(")));
            }
        }
    }

    #[test]
    fn our_compiler_is_for_the_runtime_of_the_driver() {
        const START: &str = "fossil RUNTIME_SOURCES: str = ";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../compiler/src/main.nc");
        let main = fs::read_to_string(path).unwrap();
        let held = main.lines().find(|line| line.starts_with(START));
        let needed = format!("{START}\"{}\";", runtime_sources());
        assert!(
            held == Some(&needed),
            "The sources of the runtime are not those that our compiler is for. If the code that \
             it writes still fits them, change this line in compiler/src/main.nc:\n  {}\nto\n  \
             {needed}",
            held.unwrap_or("(it is missing)")
        );
    }

    #[test]
    fn a_fingerprint_is_the_same_everywhere_and_tells_parts_apart() {
        // The start value, and that times the prime eight times for the length of an empty part.
        assert_eq!(fingerprint(&[]), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fingerprint(&[""]), 0xa8c7_f832_281a_39c5);
        assert_ne!(fingerprint(&["ab", "c"]), fingerprint(&["a", "bc"]));
        assert_ne!(fingerprint(&["a", ""]), fingerprint(&["", "a"]));
    }

    #[test]
    fn rites_that_the_tomes_define_get_other_names_in_c() {
        for target in TARGETS {
            let names: Vec<_> = replaced_rites(target).collect();
            let unique: BTreeSet<_> = names.iter().collect();
            assert_eq!(unique.len(), names.len());
            assert!(names.contains(&"vec_push"));
            assert!(names.contains(&"memory_lesion"));
            // The runtime in C leaves this one out by itself.
            assert!(!names.contains(&"block_take"));
            let defined = |is_memory: bool| {
                runtime_tomes(target)
                    .iter()
                    .filter(|tome| MEMORY_TOMES.contains(&tome.module) == is_memory)
                    .flat_map(|tome| tome.text.lines())
                    .filter(|line| line.contains("extern \"C\" rite necrosis_rt_"))
                    .filter(|line| !line.ends_with(';'))
                    .count()
            };
            assert_eq!(names.len(), defined(false));
            assert!(defined(true) > 0);
        }
    }

    #[test]
    fn a_refusal_has_the_place_that_the_compiler_gives() {
        for (said, place, reason) in [
            (
                "no native code: refused 0 4 18",
                (0, 4, 18),
                "native code does not support surfaces and design tokens",
            ),
            ("E904 1 2 3 no: this", (1, 2, 3), "no: this"),
            ("1 2 3: no `this`", (1, 2, 3), "no `this`"),
        ] {
            let Some(CodegenError::Refused {
                place: found,
                reason: given,
            }) = refusal(said, 2)
            else {
                panic!("{said}");
            };
            assert_eq!((found, given.as_str()), (place, reason));
        }
        assert!(refusal("2 2 3: in no tome", 2).is_none());
        assert!(refusal("no native code for a project with lesions\nE101 0 1 2 a", 2).is_none());
    }
}
