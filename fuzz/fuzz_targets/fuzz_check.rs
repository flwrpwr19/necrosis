#![no_main]

use libfuzzer_sys::fuzz_target;
use necrosis_diags::{Renderer, SourceMap};
use necrosis_resolve::{query::Database, Module};

fuzz_target!(|input: &[u8]| {
    let source = String::from_utf8_lossy(input);
    let mut sources = SourceMap::new();
    let mut database = Database::default();
    let modules: Vec<_> = ["app", "lib"]
        .into_iter()
        .zip(source.splitn(2, '\0'))
        .map(|(name, text)| {
            let file = sources.add_file(name, text);
            database.set_source(file, text);
            Module::new(file, [name])
        })
        .collect();
    let report = necrosis_check::check(&mut database, &modules);
    if !report.lesions.is_empty() {
        let _ = Renderer { color: false }.render(&sources, &report.lesions);
    }
});
