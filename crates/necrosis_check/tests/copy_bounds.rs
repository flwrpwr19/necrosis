use necrosis_check::{check, verify, Report};
use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module};

fn project(source: &str) -> (Database, [Module; 1]) {
    let file = FileId(0);
    let mut db = Database::default();
    db.set_source(file, source);
    (db, [Module::new(file, ["app"])])
}

fn report(source: &str) -> Report {
    let (mut db, modules) = project(source);
    check(&mut db, &modules)
}

#[test]
fn generic_filter_fixture_passes_strict_verification() {
    let fixture = include_str!("../../necrosis_syntax/tests/cases/positive/filter.nc");
    let (mut db, modules) = project(fixture);
    let program = verify(&mut db, &modules).unwrap();
    assert!(program.report().lesions.is_empty());
}

#[test]
fn copy_bound_permits_reusing_a_generic_value_and_forwarding_the_bound() {
    let (mut db, modules) = project(
        "rite twice[T: Copy](value: T) -> (T, T) { return (value, value); }
         rite forward[T: Copy](value: T) -> (T, T) { return twice(value); }
         rite main() -> (int, int) { return forward(1); }",
    );
    verify(&mut db, &modules).unwrap();
}

#[test]
fn copy_bound_accepts_derived_records_with_copy_arguments() {
    let (mut db, modules) = project(
        "tissue Wrapped[T] { value: T, }
         derive Copy for Wrapped;
         rite dup[T: Copy](value: T) -> (T, T) { return (value, value); }
         rite main() -> (Wrapped[int], Wrapped[int]) { return dup(Wrapped { value: 1 }); }",
    );
    verify(&mut db, &modules).unwrap();
}

#[test]
fn copy_bound_rejects_derived_records_when_a_required_argument_is_owned() {
    let result = report(
        "tissue Wrapped[T] { value: T, }
         derive Copy for Wrapped;
         rite dup[T: Copy](value: T) -> (T, T) { return (value, value); }
         rite main() { dup(Wrapped { value: ~\"hello\" }); }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E213");
    assert!(result.lesions[0].message.ends_with("graft `Copy`"));
}

#[test]
fn copy_bound_rejects_an_exclusive_reference() {
    let result = report(
        "rite discard[T: Copy](value: T) {}
         rite main(value: &mut int) { discard(value); }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E213");
}

#[test]
fn copy_bound_controls_method_impl_applicability() {
    let (mut db, modules) = project(
        "tissue Wrapped[T] { value: T, }
         derive Copy for Wrapped;
         tissue Host[T] { value: T, }
         impl[T: Copy] Host[T] {
             rite read_twice(&self) -> (T, T) { return (self.value, self.value); }
         }
         rite main(host: &Host[Wrapped[int]]) -> (Wrapped[int], Wrapped[int]) {
             return host.read_twice();
         }",
    );
    verify(&mut db, &modules).unwrap();
}
