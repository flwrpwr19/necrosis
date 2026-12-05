use necrosis_borrow::check;
use necrosis_diags::FileId;
use necrosis_infer::infer;
use necrosis_resolve::{query::Database, Module};

#[test]
fn aggregate_return_keeps_its_input_loan_live_in_the_caller() {
    let source = "tissue View { item: &mut int, }
        rite wrap(item: &mut int) -> View { return View { item: item }; }
        rite main() {
            vessel mut count = 0;
            vessel view = wrap(&mut count);
            count = 1;
            *view.item = 2;
        }";
    conflict(
        source,
        "E305",
        "count = 1;",
        "vessel view = wrap(&mut count);",
    );
}

#[test]
fn elided_reference_result_also_keeps_loans_from_aggregate_arguments() {
    conflict(
        "tissue View { item: &int, }
         rite pick(fallback: &int, view: View) -> &int { return view.item; }
         rite main() {
             vessel mut count = 0;
             vessel fallback = 2;
             vessel chosen = pick(&fallback, View { item: &count });
             count = 1;
             vessel _read = *chosen;
         }",
        "E304",
        "count = 1;",
        "vessel chosen = pick(&fallback, View { item: &count });",
    );
}

fn conflict(source: &str, code: &str, operation: &str, reckoning: &str) {
    let file = FileId(0);
    let mut db = Database::default();
    db.set_source(file, source);
    let resolved = db.resolve(&[Module::new(file, ["app"])]);
    let inferred = infer(&resolved);
    assert!(inferred.lesions.is_empty(), "{:?}", inferred.lesions);
    let outcome = check(&resolved, &inferred);
    assert!(outcome.deferred.is_empty(), "{:?}", outcome.deferred);
    let [lesion] = outcome.lesions.as_slice() else {
        panic!("expected a single lesion: {:?}", outcome.lesions);
    };
    assert_eq!(lesion.code, code);
    assert_eq!(
        &source[lesion.span.start as usize..lesion.span.end as usize],
        operation
    );
    let origin = lesion.reckoning[0];
    assert_eq!(
        &source[origin.start as usize..origin.end as usize],
        reckoning
    );
}
