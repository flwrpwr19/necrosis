use necrosis_codegen::own::Kind;
use necrosis_diags::SourceMap;
use necrosis_resolve::{query::Database, Module};

const TOMES: &[(&str, &str)] = &[
    ("collections", include_str!("../../stdlib/collections.nc")),
    ("env", include_str!("../../stdlib/env.nc")),
    ("fmt", include_str!("../../stdlib/fmt.nc")),
    ("io", include_str!("../../stdlib/io.nc")),
    ("iter", include_str!("../../stdlib/iter.nc")),
    ("option", include_str!("../../stdlib/option.nc")),
    ("result", include_str!("../../stdlib/result.nc")),
    ("str", include_str!("../../stdlib/str.nc")),
    ("theme", include_str!("../../stdlib/theme.nc")),
];

const ANATOMY_PATH: [&str; 3] = ["std", "ui", "anatomy"];
const ANATOMY: &str = include_str!("../../stdlib/anatomy.nc");

pub(super) fn add(sources: &mut SourceMap, database: &mut Database, modules: &mut Vec<Module>) {
    if modules.iter().any(|module| module.path == ["std"]) {
        return;
    }
    for &(name, source) in TOMES {
        if modules.iter().any(|module| module.path == ["std", name]) {
            continue;
        }
        let file = sources.add_file(&format!("<std>/{name}.nc"), source);
        database.set_source(file, source);
        modules.push(Module::bundled_std(file, name));
    }
    if !modules.iter().any(|module| module.path == ANATOMY_PATH) {
        let graph = database.tome_graph();
        let imports_anatomy = modules.iter().any(|module| {
            graph.imports(module.file).iter().any(|import| {
                import
                    .path
                    .iter()
                    .map(String::as_str)
                    .take(3)
                    .eq(ANATOMY_PATH)
            })
        });
        if imports_anatomy {
            add_anatomy(sources, database, modules);
        }
    }
}

/// What our own compiler takes a tome that `add` gives for. It knows the anatomy only as a
/// tome like others.
pub(super) fn kind(path: &[String]) -> Kind {
    if path == ANATOMY_PATH {
        Kind::Tome
    } else {
        Kind::Std
    }
}

fn add_anatomy(sources: &mut SourceMap, database: &mut Database, modules: &mut Vec<Module>) {
    let file = sources.add_file("<std>/ui/anatomy.nc", ANATOMY);
    database.set_source(file, ANATOMY);
    modules.push(Module::new(file, ANATOMY_PATH));
}

pub(super) fn all(sources: &mut SourceMap, database: &mut Database) -> Vec<Module> {
    let mut modules = Vec::new();
    add(sources, database, &mut modules);
    add_anatomy(sources, database, &mut modules);
    modules
}
