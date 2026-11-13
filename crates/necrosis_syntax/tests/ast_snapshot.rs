//! Snapshot coverage for the spec §14 corpus.
//!
//! Task 5 establishes the corpus and the insta wiring; the parser lands in
//! task 6, so for now the snapshot records the token stream of every program
//! and proves each file is lexically clean. Task 7 replaces the payload with
//! the parsed `Tome` (and asserts zero lesions).

use std::fs;
use std::path::Path;

use necrosis_diags::FileId;
use necrosis_syntax::{lex, TokenKind};

const FILE: FileId = FileId(0);

/// Every `tests/cases/positive/*.nc`, sorted by file name.
fn corpus() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases/positive");
    let mut files: Vec<(String, String)> = fs::read_dir(dir)
        .expect("corpus directory exists")
        .map(|entry| {
            let path = entry.expect("readable corpus entry").path();
            let name = path
                .file_name()
                .expect("corpus file has a name")
                .to_string_lossy()
                .into_owned();
            let src = fs::read_to_string(&path).expect("corpus file is UTF-8");
            (name, src)
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

#[test]
fn corpus_lexes_cleanly() {
    let mut inventory = Vec::new();

    for (name, src) in corpus() {
        let result = lex(FILE, &src);
        assert!(
            result.lesions.is_empty(),
            "{name} produced lesions: {:?}",
            result.lesions
        );

        let kinds: Vec<TokenKind> = result.tokens.iter().map(|t| t.kind).collect();
        inventory.push((name, kinds));
    }

    assert_eq!(
        inventory.len(),
        6,
        "the §14 corpus has six distinct programs"
    );
    insta::assert_debug_snapshot!(inventory);
}
