use necrosis_borrow::{check, BorrowOutcome};
use necrosis_diags::FileId;
use necrosis_infer::infer;
use necrosis_resolve::{query::Database, Module};

fn analyze(source: &str) -> BorrowOutcome {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(file, source);
    let resolved = database.resolve(&[Module::new(file, ["app"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let inferred = infer(&resolved);
    assert!(inferred.lesions.is_empty(), "{:?}", inferred.lesions);
    check(&resolved, &inferred)
}

fn conflict(source: &str, code: &str, operation: &str, origin: &str) {
    let result = analyze(source);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, code);
    let at = |span: necrosis_diags::Span| &source[span.start as usize..span.end as usize];
    assert_eq!(at(lesion.span), operation);
    assert_eq!(lesion.reckoning.len(), 1);
    assert_eq!(at(lesion.reckoning[0]), origin);
}

#[test]
fn dynamic_index_keeps_each_candidate_lender_live() {
    conflict(
        "rite main(index: int) {
            vessel first = 1; vessel mut second = 2;
            vessel values = [&first, &second]; vessel selected = values[index];
            second = 3; vessel _read = *selected;
        }",
        "E304",
        "second = 3;",
        "vessel values = [&first, &second];",
    );
}

#[test]
fn array_of_local_references_cannot_escape() {
    conflict(
        "rite make() -> [&int; 1] { vessel n = 1; return [&n]; }",
        "E306",
        "return [&n];",
        "return [&n];",
    );
}

#[test]
fn exclusive_array_element_can_move_independently() {
    let result = analyze(
        "rite main() { vessel mut n = 0; vessel mut m = 1;
         vessel values = [&mut n, &mut m]; vessel item = values[0];
         *item = 2; n = 3; *values[1] = n; }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn exclusive_array_element_cannot_move_twice() {
    conflict(
        "rite main() { vessel mut n = 0; vessel values = [&mut n];
         vessel _first = values[0]; vessel _again = values[0]; }",
        "E301",
        "vessel _again = values[0];",
        "vessel _first = values[0];",
    );
}

#[test]
fn dynamic_dereference_keeps_each_exclusive_lender_live() {
    conflict(
        "rite update(index: int) {
          vessel mut n = 0; vessel mut m = 1; vessel values = [&mut n, &mut m];
          m = 2; *values[index] = 3;
        }",
        "E305",
        "m = 2;",
        "vessel values = [&mut n, &mut m];",
    );
}

#[test]
fn exclusive_reference_array_rejects_overlapping_borrows() {
    conflict(
        "rite main() { vessel mut n = 0; vessel _values = [&mut n, &mut n]; }",
        "E305",
        "vessel _values = [&mut n, &mut n];",
        "vessel _values = [&mut n, &mut n];",
    );
}
