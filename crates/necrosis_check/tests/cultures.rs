use necrosis_check::{verify, VerifiedProgram};
use necrosis_diags::FileId;
use necrosis_resolve::{
    query::{Database, SymbolKind},
    Module,
};

fn inspect(source: &str) -> Result<VerifiedProgram, necrosis_check::Report> {
    let file = FileId(0);
    let mut db = Database::default();
    db.set_source(file, source);
    verify(&mut db, &[Module::new(file, ["app"])])
}

#[test]
fn discovers_verified_cultures_without_an_application_entry() {
    let program = inspect(
        "rite twice(n: int) -> int { return n + n; }
         culture doubles { assert_eq(twice(21), 42); }
         culture flags { assert_eq(true, false); }",
    )
    .unwrap();
    let names: Vec<_> = program
        .resolved()
        .definitions
        .iter()
        .filter(|definition| definition.kind == Some(SymbolKind::Culture))
        .map(|definition| definition.name.as_str())
        .collect();
    assert_eq!(names, ["doubles", "flags"]);
}

#[test]
fn assertions_reject_different_operand_types() {
    let report = inspect("culture mixed { assert_eq(1, true); }").unwrap_err();
    assert!(
        report.lesions.iter().any(|lesion| lesion.code == "E201"),
        "{report:?}"
    );
}

#[test]
fn assertions_require_equality_on_the_operand() {
    let report = inspect("culture owned { assert_eq(~\"one\", ~\"two\"); }").unwrap_err();
    assert!(
        report.lesions.iter().any(|lesion| lesion.code == "E213"),
        "{report:?}"
    );
}
