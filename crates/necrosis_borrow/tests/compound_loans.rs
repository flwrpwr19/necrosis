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
    assert_eq!(
        &source[lesion.span.start as usize..lesion.span.end as usize],
        operation
    );
    assert_eq!(lesion.reckoning.len(), 1);
    let first = lesion.reckoning[0];
    assert_eq!(&source[first.start as usize..first.end as usize], origin);
}

#[test]
fn enclosing_record_cannot_escape_with_local_reference() {
    conflict(
        "tissue View { field: &int, }
         rite make() -> View { vessel n = 0; return View { field: &n }; }",
        "E306",
        "return View { field: &n };",
        "return View { field: &n };",
    );
}

#[test]
fn tuple_rejects_conflicting_mutable_element_borrows() {
    conflict(
        "rite main() { vessel mut n = 0; vessel _both = (&mut n, &mut n); }",
        "E305",
        "vessel _both = (&mut n, &mut n);",
        "vessel _both = (&mut n, &mut n);",
    );
}

#[test]
fn tuple_can_carry_a_shared_reference_past_its_last_use() {
    let result = analyze(
        "rite main() {
             vessel mut n = 0;
             vessel pair = (&n, true);
             match pair { (reference, _) => { vessel _read = *reference; }, }
             n = 1;
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn mutable_record_borrow_transfers_with_the_field() {
    conflict(
        "tissue View { field: &mut int, }
         rite main() { vessel mut n = 0; vessel view = View { field: &mut n };
          vessel reference = view.field; n = 1; *reference = 2; }",
        "E305",
        "n = 1;",
        "vessel view = View { field: &mut n };",
    );
}

#[test]
fn replacing_a_reference_field_releases_the_old_lender() {
    let result = analyze(
        "tissue View { field: &int, }
         rite main() { vessel mut n = 0; vessel m = 1;
          vessel mut view = View { field: &n }; n = 2;
          view.field = &m; vessel _read = *view.field; }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn replacing_a_reference_field_tracks_the_new_lender() {
    conflict(
        "tissue View { field: &int, }
         rite main() { vessel n = 0; vessel mut m = 1;
          vessel mut view = View { field: &n }; view.field = &m;
          m = 2; vessel _read = *view.field; }",
        "E304",
        "m = 2;",
        "view.field = &m;",
    );
}

#[test]
fn replacing_a_reference_field_keeps_the_sibling_loan_live() {
    conflict(
        "tissue View { field: &int, sibling: &int, }
         rite main() { vessel n = 0; vessel m = 1; vessel mut sibling = 2;
          vessel mut view = View { field: &n, sibling: &sibling }; view.field = &m;
          sibling = 3; vessel _read = *view.field + *view.sibling; }",
        "E304",
        "sibling = 3;",
        "vessel mut view = View { field: &n, sibling: &sibling };",
    );
}

#[test]
fn a_replacement_cannot_escape_a_shorter_scope() {
    let source = "tissue View { field: &int, }
         rite main() { vessel n = 0; vessel mut view = View { field: &n };
          { vessel local = 1; view.field = &local; }; vessel _read = *view.field; }";
    let result = analyze(source);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E306");
    assert_eq!(lesion.reckoning.len(), 1);
    let origin = lesion.reckoning[0];
    assert_eq!(
        &source[origin.start as usize..origin.end as usize],
        "view.field = &local;"
    );
}

#[test]
fn replacing_a_moved_field_reinitializes_that_field() {
    let result = analyze(
        "tissue View { field: &mut int, }
         rite main() { vessel mut n = 0; vessel mut m = 1;
          vessel mut view = View { field: &mut n }; vessel old = view.field; *old = 2;
          view.field = &mut m; *view.field = 3; }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn replacing_a_field_does_not_reinitialize_a_moved_sibling() {
    conflict(
        "tissue View { field: &int, sibling: &mut int, }
         rite main() { vessel n = 0; vessel m = 1; vessel mut s = 2;
          vessel mut view = View { field: &n, sibling: &mut s };
          vessel _old = view.sibling; view.field = &m;
          vessel _read = *view.field; *view.sibling = 3; }",
        "E301",
        "*view.sibling = 3;",
        "vessel _old = view.sibling;",
    );
}

#[test]
fn record_borrow_lives_through_projected_dereference() {
    conflict(
        "tissue View { field: &int, }
         rite main() { vessel mut n = 0; vessel view = View { field: &n };
          n = 1; vessel _read = *view.field; }",
        "E304",
        "n = 1;",
        "vessel view = View { field: &n };",
    );
}

#[test]
fn writing_an_ordinary_sibling_field_preserves_borrow_provenance() {
    conflict(
        "tissue View { field: &int, count: int, }
         rite main() { vessel mut n = 0; vessel mut view = View { field: &n, count: 0 };
          n = 1; view.count = 1; vessel _read = *view.field; }",
        "E304",
        "n = 1;",
        "vessel mut view = View { field: &n, count: 0 };",
    );
}

#[test]
fn consumed_mutable_field_cannot_be_read_again() {
    conflict(
        "tissue View { field: &mut int, }
         rite main() { vessel mut n = 0; vessel view = View { field: &mut n };
          vessel _first = view.field; vessel _second = view.field; }",
        "E301",
        "vessel _second = view.field;",
        "vessel _first = view.field;",
    );
}

#[test]
fn function_argument_keeps_nested_compound_loan_live() {
    conflict(
        "tissue View { field: &int, }
         rite inspect(item: (View, bool), n: &mut int) {}
         rite main() { vessel mut n = 0; vessel view = View { field: &n };
          inspect((view, true), &mut n); }",
        "E304",
        "inspect((view, true), &mut n);",
        "vessel view = View { field: &n };",
    );
}

#[test]
fn moving_a_record_does_not_drop_its_reference() {
    conflict(
        "tissue View { field: &int, }
         rite main() { vessel mut n = 0; vessel view = View { field: &n };
          vessel replacement = view; n = 1; vessel _read = *replacement.field; }",
        "E304",
        "n = 1;",
        "vessel view = View { field: &n };",
    );
}

#[test]
fn replacing_a_whole_record_releases_the_old_reference() {
    let result = analyze(
        "tissue View { field: &int, }
         rite main() { vessel mut n = 0; vessel next = 1;
          vessel mut view = View { field: &n }; vessel _old = *view.field;
          view = View { field: &next }; n = 1; vessel _read = *view.field; }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn returning_one_field_ignores_an_unreturned_local_sibling() {
    let result = analyze(
        "tissue Pair { chosen: &mut int, scratch: &mut int, }
         rite choose(input: &'a mut int) -> &'a mut int {
             vessel mut local = 1;
             vessel pair = Pair { chosen: input, scratch: &mut local };
             return pair.chosen;
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn a_moved_field_no_longer_holds_its_loan_through_sibling_uses() {
    let result = analyze(
        "tissue Pair { left: &mut int, right: &mut int, }
         rite main() {
             vessel mut x = 0; vessel mut y = 0;
             vessel pair = Pair { left: &mut x, right: &mut y };
             vessel target = pair.left;
             *target = 1;
             x = 2;
             *pair.right = x;
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}
