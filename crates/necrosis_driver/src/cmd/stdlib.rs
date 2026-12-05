use necrosis_diags::SourceMap;
use necrosis_resolve::{query::Database, Module};

const TOMES: &[(&str, &str)] = &[
    ("collections", include_str!("../../stdlib/collections.nc")),
    ("fmt", include_str!("../../stdlib/fmt.nc")),
    ("io", include_str!("../../stdlib/io.nc")),
    ("iter", include_str!("../../stdlib/iter.nc")),
    ("option", include_str!("../../stdlib/option.nc")),
    ("result", include_str!("../../stdlib/result.nc")),
    ("str", include_str!("../../stdlib/str.nc")),
];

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
}
