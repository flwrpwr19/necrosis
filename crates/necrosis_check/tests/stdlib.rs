use necrosis_check::{check, Report};
use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module};

fn report(source: &str) -> Report {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(file, source);
    check(&mut database, &[Module::new(file, ["app"])])
}

fn passes(source: &str) {
    let result = report(source);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
    assert!(
        result.deferred_ownership.is_empty(),
        "{:?}",
        result.deferred_ownership
    );
}

#[test]
fn result_example_checks_through_the_semantic_pipeline() {
    passes(include_str!(
        "../../necrosis_syntax/tests/cases/positive/result.nc"
    ));
}

#[test]
fn read_line_returns_a_string_or_an_io_error() {
    passes(
        "graft std::io as stream; rite input() -> Result[str, str] { return stream::read_line(); }",
    );
}

#[test]
fn formatting_display_returns_a_string() {
    passes("graft std::fmt::display; rite main() -> str { return display(42); }");
}

#[test]
fn string_transforms_are_shared_methods() {
    passes(
        r#"rite words(value: &str) -> std::collections::Vec[str] { return value.trim().uppercase().split(" "); }"#,
    );
}

#[test]
fn builtin_calls_reject_incorrect_arguments() {
    let result = report("rite main(value: &str) { io::read_line(1); value.uppercase(true); value.trim(1); value.split(1); }");
    assert_eq!(result.lesions.len(), 4, "{:?}", result.lesions);
    assert!(result.lesions.iter().all(|lesion| lesion.code == "E201"));
}

#[test]
fn set_and_queue_keep_independent_element_types() {
    passes(
        "graft std::collections::Set;
         graft std::collections::Queue as Work;
         rite queue() -> Option[str] {
             vessel mut seen: Set[int] = Set::new();
             vessel mut pending = Work::new();
             vessel added: bool = seen.insert(7);
             if added && seen.contains(7) && seen.len() == 1 { pending.push(\"A\"); }
             return pending.pop();
         }",
    );
}

#[test]
fn set_and_queue_check_element_type_and_mutability() {
    let result = report(
        "graft std::collections;
         rite main(seen: &collections::Set[int], pending: &mut collections::Queue[bool]) {
             seen.insert(7);
             seen.contains(true);
             pending.push(40);
         }",
    );
    assert_eq!(result.lesions.len(), 3, "{:?}", result.lesions);
    assert!(result.lesions.iter().all(|lesion| lesion.code == "E201"));
}

#[test]
fn queue_peek_borrows_the_element() {
    passes("rite inspect(pending: &std::collections::Queue[int]) -> Option[&int] { return pending.peek(); }");
}

#[test]
fn string_slice_takes_two_integer_byte_offsets_and_returns_option() {
    passes("rite slice(value: &str, start: int, end: int) -> Option[str] { return value.slice(start, end); }");
}

#[test]
fn reference_storage_in_set_and_queue_defers_ownership() {
    let result = report(
        "graft std::collections;
         rite main() {
             vessel item = 42;
             vessel mut seen: collections::Set[&int] = collections::Set::new();
             vessel mut pending: collections::Queue[&int] = collections::Queue::new();
             seen.insert(&item);
             pending.push(&item);
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
    assert!(!result.deferred_ownership.is_empty());
}
