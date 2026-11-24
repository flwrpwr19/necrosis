//! End-to-end conformance for Phase 2 language features.

use necrosis_check::check;
use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module};

fn core(source: &str) {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(file, source);
    let report = check(&mut database, &[Module::new(file, ["core"])]);
    assert!(report.lesions.is_empty(), "{:?}", report.lesions);
    assert!(
        report.deferred_types.is_empty(),
        "{:?}",
        report.deferred_types
    );
    assert!(
        report.deferred_ownership.is_empty(),
        "{:?}",
        report.deferred_ownership
    );
}

#[test]
fn user_defined_enum_flows_through_the_semantic_pipeline() {
    core(
        "tissue Message[T] { Payload(T), End, }
         rite main() -> int {
             vessel value = Message::Payload(42);
             return match value { Message::Payload(n) => n, Message::End => 0, };
         }",
    );
}

#[test]
fn derived_copy_records_can_be_used_after_passing_by_value() {
    core(
        "tissue Point { x: int, y: int, }
         derive Copy for Point;
         rite take(point: Point) {}
         rite main() -> int {
             vessel p = Point { x: 42, y: 0 };
             take(p);
             return p.x;
         }",
    );
}

#[test]
fn copy_derivation_accepts_nested_wrappers_with_conditional_fields() {
    core(
        "tissue Boxed[T] { payload: T, }
         derive Copy for Boxed;
         tissue Choice[T] { Selected(T), Empty, }
         derive Copy for Choice;
         rite take(x: Choice[Boxed[Boxed[int]]]) {}
         rite main() {
             vessel value = Choice::Selected(Boxed { payload: Boxed { payload: 1 } });
             take(value);
             take(value);
         }",
    );
}

#[test]
fn a_derived_generic_with_owned_payload_still_moves() {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(
        file,
        "tissue Boxed[T] { payload: T, }
        derive Copy for Boxed;
        rite take(value: Boxed[~str]) {}
        rite main() { vessel value = Boxed { payload: ~\"hello\" }; take(value); take(value); }",
    );
    let report = check(&mut database, &[Module::new(file, ["core"])]);
    assert_eq!(report.lesions.len(), 1, "{:?}", report.lesions);
    assert_eq!(report.lesions[0].code, "E301");
    assert!(report.deferred_types.is_empty() && report.deferred_ownership.is_empty());
}

#[test]
fn unused_generic_arguments_do_not_require_copy() {
    core(
        "tissue Marker[T] { count: int, } derive Copy for Marker;
         rite consume(marker: Marker[~str]) {}
         rite main() {
             vessel marker: Marker[~str] = Marker { count: 1 };
             consume(marker);
             consume(marker);
         }",
    );
}

#[test]
fn inherent_method_calls_pass_types_and_ownership() {
    let mut database = Database::default();
    let file = FileId(0);
    let source = "tissue Counter { value: int, }
        impl Counter { rite read(&self) -> int { return self.value; } }
        rite main(counter: Counter) -> int { return counter.read(); }";
    database.set_source(file, source);
    let report = check(&mut database, &[Module::new(file, ["core"])]);
    assert!(report.lesions.is_empty(), "{:?}", report.lesions);
    assert!(
        report.deferred_types.is_empty(),
        "{:?}",
        report.deferred_types
    );
    assert!(
        report.deferred_ownership.is_empty(),
        "{:?}",
        report.deferred_ownership
    );
}

#[test]
fn generic_method_arguments_flow_through_the_semantic_pipeline() {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(
        file,
        "tissue Cell[T] { value: T, }
         impl[Item] Cell[Item] {
             rite pair[Other](self, other: Other) -> (Item, Other) {
                 return (self.value, other);
             }
         }
         rite main(cell: Cell[int]) -> (int, bool) { return cell.pair(true); }",
    );
    let report = check(&mut database, &[Module::new(file, ["core"])]);
    assert!(report.lesions.is_empty(), "{:?}", report.lesions);
    assert!(
        report.deferred_types.is_empty(),
        "{:?}",
        report.deferred_types
    );
    assert!(
        report.deferred_ownership.is_empty(),
        "{:?}",
        report.deferred_ownership
    );
}

#[test]
fn uncalled_graft_method_still_checks_ownership() {
    let mut database = Database::default();
    let file = FileId(0);
    let source = "graft Inspect { rite read(&self) -> &int; }
         tissue Counter { value: int, }
         impl Inspect for Counter {
             rite read(&self) -> &int {
                 vessel n = self.value;
                 return &n;
             }
         }
         rite main() {}";
    database.set_source(file, source);
    let report = check(&mut database, &[Module::new(file, ["core"])]);
    assert_eq!(report.lesions.len(), 1, "{:?}", report.lesions);
    assert_eq!(report.lesions[0].code, "E306");
    assert!(
        report.deferred_types.is_empty(),
        "{:?}",
        report.deferred_types
    );
    assert!(
        report.deferred_ownership.is_empty(),
        "{:?}",
        report.deferred_ownership
    );
    let span = report.lesions[0].span;
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        "return &n;"
    );
}
