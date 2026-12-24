//! The C runtime for LLVM programs: one object to link, and copies that every tome can inline.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::llvm::{clang, invoke, triple};
use crate::{cache, CodegenError, Target, RUNTIME};

/// What a tome's module needs so that Clang can inline the runtime into it.
pub(crate) struct Copies {
    /// Function attributes that Clang gives its own functions for this target.
    pub attributes: String,
    /// Bitcode of the runtime's functions, which emits no code of its own, or none for a
    /// target whose C headers Clang lacks here.
    pub bitcode: Option<Vec<u8>>,
}

pub(crate) struct Runtime {
    pub copies: Copies,
    /// The runtime with `main`. The copies use its state and need it, not another build.
    pub object: Option<Vec<u8>>,
}

impl Runtime {
    /// Without a `directory` nothing is cached.
    pub fn new(
        startup: &str,
        target: Target,
        directory: Option<&Path>,
    ) -> Result<Self, CodegenError> {
        let cached = |name, compile: &dyn Fn() -> Result<Vec<u8>, CodegenError>| match directory {
            Some(directory) => cache::llvm_runtime(directory, name, startup, target, compile),
            None => compile(),
        };
        let attributes = cached("runtime.attributes", &|| {
            // The newline keeps the entry of a Clang without attributes from being empty.
            attributes(target).map(|text| format!("{text}\n").into_bytes())
        })?;
        let (mut bitcode, mut object) = (None, None);
        // A cross build has C headers only in `NECROSIS_TARGET_CC`, which compiles the runtime.
        if target.is_host() {
            let ir = cached("runtime.ir", &|| {
                ir(startup, target).map(String::into_bytes)
            })?;
            let ir = String::from_utf8_lossy(&ir);
            let part = |role| assemble(&share_locals(&ir, role), role, target);
            bitcode = Some(cached("runtime.bitcode", &|| part(Role::Copy))?);
            object = Some(cached("runtime.object", &|| part(Role::Runtime))?);
        }
        Ok(Self {
            copies: Copies {
                attributes: String::from_utf8_lossy(&attributes).trim().into(),
                bitcode,
            },
            object,
        })
    }
}

fn ir(startup: &str, target: Target) -> Result<String, CodegenError> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("runtime.c");
    fs::write(&source, format!("{RUNTIME}\n{startup}"))?;
    invoke(
        clang()
            .args(["-std=c11", "-O2", "-fPIC", "-target", triple(target)])
            .args(["-S", "-emit-llvm", "-o", "-"])
            .arg(source),
    )
}

fn assemble(ir: &str, role: Role, target: Target) -> Result<Vec<u8>, CodegenError> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("runtime.ll");
    let output = directory.path().join("runtime.out");
    fs::write(&source, ir)?;
    let mut command = clang();
    command.args(["-fPIC", "-Wno-override-module", "-target", triple(target)]);
    match role {
        Role::Runtime => command.arg("-O2"),
        Role::Copy => command.args(["-emit-llvm", "-Xclang", "-disable-llvm-passes"]),
    };
    invoke(
        command
            .args(["-x", "ir", "-c"])
            .arg(source)
            .arg("-o")
            .arg(&output),
    )?;
    Ok(fs::read(output)?)
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// Defines everything.
    Runtime,
    /// Shows the optimizer the definitions of the runtime, which it may inline but not emit.
    Copy,
}

/// Give the runtime's `static` functions and variables names that its copies in other objects
/// can use, and turn all definitions into what `role` needs.
fn share_locals(ir: &str, role: Role) -> String {
    let locals: BTreeSet<_> = ir
        .lines()
        .filter_map(|line| {
            if let Some(line) = line.strip_prefix("define internal ") {
                return Some(symbol(line.split_once('@')?.1));
            }
            let (name, definition) = line.strip_prefix('@')?.split_once(" = ")?;
            definition.starts_with("internal ").then_some(name)
        })
        .collect();
    let mut shared = String::with_capacity(ir.len());
    for line in ir.lines() {
        // Every other part is inside a string, which cannot contain a quote.
        for (index, part) in define(line, role).split('"').enumerate() {
            if index > 0 {
                shared.push('"');
            }
            if index % 2 == 1 {
                shared.push_str(part);
                continue;
            }
            for (index, part) in part.split('@').enumerate() {
                if index > 0 {
                    shared.push('@');
                    if locals.contains(symbol(part)) {
                        shared.push_str("necrosis_rt_local.");
                    }
                }
                shared.push_str(part);
            }
        }
        shared.push('\n');
    }
    shared
}

/// The symbol at the start of `text`.
fn symbol(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_ascii_alphanumeric() && !"_.$-".contains(c));
    &text[..end.unwrap_or(text.len())]
}

/// Change the linkage of `line` if it is a definition.
fn define(line: &str, role: Role) -> Cow<'_, str> {
    let (start, definition) = if let Some(definition) = line.strip_prefix("define ") {
        ("define ", definition)
    } else if let Some((name, definition)) = line
        .starts_with('@')
        .then(|| line.split_once(" = "))
        .flatten()
    {
        (&line[..name.len() + 3], definition)
    } else {
        return line.into();
    };
    if ["private ", "external ", "appending "]
        .iter()
        .any(|linkage| definition.starts_with(linkage))
    {
        return line.into();
    }
    let copy = match role {
        Role::Runtime => "",
        Role::Copy => "available_externally ",
    };
    if let Some(definition) = definition.strip_prefix("internal ") {
        return format!("{start}{copy}hidden {definition}").into();
    }
    if role == Role::Runtime {
        return line.into();
    }
    let definition = definition.strip_prefix("dso_local ").unwrap_or(definition);
    format!("{start}{copy}{definition}").into()
}

fn attributes(target: Target) -> Result<String, CodegenError> {
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("empty.c");
    fs::write(&source, "void empty(void) {}\n")?;
    let ir = invoke(
        clang()
            .args(["-target", triple(target), "-S", "-emit-llvm", "-o", "-"])
            .arg(source),
    )?;
    Ok(processor_attributes(&ir))
}

/// LLVM inlines a function only into one whose processor has all the features of its own.
fn processor_attributes(ir: &str) -> String {
    let group = ir
        .lines()
        .find(|line| line.starts_with("attributes #0"))
        .unwrap_or_default();
    ["target-cpu", "target-features", "tune-cpu"]
        .into_iter()
        .filter_map(|name| {
            let start = group.find(&format!("\"{name}\"=\""))?;
            let value = start + name.len() + 4;
            let end = value + group[value..].find('"')?;
            Some(&group[start..=end])
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{processor_attributes, share_locals, Role};

    #[test]
    fn processor_attributes_are_taken_from_the_first_group() {
        let ir = "define void @empty() #0 {\n}\nattributes #0 = { noinline \"no-trapping-math\"=\"true\" \"target-cpu\"=\"x86-64\" \"target-features\"=\"+cx8,+sse2\" \"tune-cpu\"=\"generic\" }\n";
        assert_eq!(
            processor_attributes(ir),
            "\"target-cpu\"=\"x86-64\" \"target-features\"=\"+cx8,+sse2\" \"tune-cpu\"=\"generic\""
        );
        assert_eq!(processor_attributes("define void @empty() {\n}\n"), "");
    }

    #[test]
    fn locals_are_shared_by_the_runtime_and_its_copies() {
        let ir = r#"@owners = internal unnamed_addr global ptr null, align 8
@.str = private constant [8 x i8] c"@owners\00", align 1
@stdout = external global ptr, align 8
define internal fastcc void @grow(ptr %0) #0 {
  store ptr %0, ptr @owners, align 8
  ret void
}
define dso_local void @necrosis_rt_push(ptr %0) #0 {
  call fastcc void @grow(ptr %0), !range !1
  ret void
}
"#;
        let shared = ir
            .replace("@grow", "@necrosis_rt_local.grow")
            .replace("ptr @owners", "ptr @necrosis_rt_local.owners")
            .replace("@owners =", "@necrosis_rt_local.owners =");
        assert_eq!(
            share_locals(ir, Role::Runtime),
            shared.replace("internal", "hidden")
        );
        assert_eq!(
            share_locals(ir, Role::Copy),
            shared
                .replace("internal", "available_externally hidden")
                .replace("define dso_local", "define available_externally")
        );
    }
}
