use necrosis_check::{check, Report};
use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module};

fn report(sources: &[(&str, &str)]) -> Report {
    let mut database = Database::default();
    let modules: Vec<_> = sources
        .iter()
        .enumerate()
        .map(|(index, (name, source))| {
            let id = FileId(u32::try_from(index).unwrap());
            database.set_source(id, source);
            Module::new(id, [*name])
        })
        .collect();
    check(&mut database, &modules)
}

#[test]
fn resolution_errors_are_reported_once_and_block_dependent_stages() {
    let result = report(&[
        ("a", "rite main() { missing; vessel wrong: int = true; }"),
        ("b", "rite other() { undeclared; }"),
    ]);
    assert!(result.has_errors());
    assert_eq!(
        result
            .lesions
            .iter()
            .map(|lesion| (lesion.span.file.0, lesion.code.as_str()))
            .collect::<Vec<_>>(),
        [(0, "E101"), (1, "E101")]
    );
}

#[test]
fn type_errors_stop_ownership_analysis() {
    let result = report(&[("a", "rite main() { vessel unread: int = true; }")]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E201");
}

#[test]
fn coverage_reports_deferred_type_regions_and_ownership_bodies() {
    let result = report(&[(
        "app",
        "surface UI {} rite main() { vessel _closure = rite() {}; }",
    )]);
    assert!(!result.has_errors());
    assert_eq!(result.deferred_types.len(), 1);
    assert_eq!(result.deferred_ownership.len(), 1);
}

#[test]
fn clean_tomes_have_no_errors_or_deferred_regions() {
    let result = report(&[
        (
            "app",
            "graft math::increment; rite main() -> int { return increment(1); }",
        ),
        (
            "math",
            "expose rite increment(value: int) -> int { return value + 1; }",
        ),
    ]);
    assert!(!result.has_errors(), "{:?}", result.lesions);
    assert!(result.deferred_types.is_empty());
    assert!(result.deferred_ownership.is_empty());
}

#[test]
fn global_ownership_is_disclosed_as_partial() {
    let result = report(&[(
        "app",
        "vessel global = 0; rite main() { vessel mut n = 1; vessel _view = &mut n; }",
    )]);
    assert!(!result.has_errors(), "{:?}", result.lesions);
    assert_eq!(result.deferred_ownership.len(), 1);
}

#[test]
fn syntax_errors_stop_resolution_across_tomes() {
    let result = report(&[
        ("app", "graft lib::run; rite main() { run(); }"),
        ("lib", "expose rite run( {}"),
    ]);
    assert!(result.has_errors());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E003");
    assert_eq!(result.lesions[0].span.file, FileId(1));
}
