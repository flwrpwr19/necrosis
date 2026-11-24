use necrosis_check::{check, Report};
use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module};

fn report(source: &str) -> Report {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, source);
    check(&mut db, &[Module::new(file, ["app"])])
}

#[test]
fn derived_reads_pulse_fields_and_immutable_bindings() {
    let result = report(
        "tissue Counter { count: pulse[int], }
         surface Stats(model: Counter, factor: int) {
             derived doubled: int = model.count * factor;
             derived visible: bool = doubled > 0;
             derived direct: int = model.count;
             derived zero: bool = model.count == 0;
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn derived_initializer_type_is_checked() {
    let result = report("surface Stats { derived count: int = false; }");
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E201");
}

#[test]
fn derived_cannot_write_even_to_a_pulse() {
    let source = "surface Stats(input: pulse[int]) { derived output: int = input = 2; }";
    let result = report(source);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E403");
    assert!(source[lesion.span.start as usize..lesion.span.end as usize].contains("input = 2"));
}

#[test]
fn derived_cannot_observe_mutable_local_or_global_storage() {
    let result = report(
        "vessel mut global = 1;
         surface Stats {
             vessel mut local = 2;
             derived a: int = global;
             derived b: int = local;
         }",
    );
    assert_eq!(result.lesions.len(), 2, "{:?}", result.lesions);
    assert!(result
        .lesions
        .iter()
        .all(|lesion| lesion.code == "E403" && lesion.reckoning.len() == 1));
}

#[test]
fn derived_rejects_calls_with_unverified_effects() {
    let result = report(
        "graft std::io; rite observe() -> int { io::println(1); return 1; }
         surface Stats { derived output: int = observe(); }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E403");
}

#[test]
fn surface_event_can_write_the_payload_of_an_immutable_model() {
    let result = report(
        "tissue Counter { count: pulse[int], }
         surface Stats(model: Counter) {
             Button(\"Increment\", on_press: rite() { model.count = model.count + 1; })
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn surface_event_pulse_write_checks_payload_type() {
    let result = report(
        "surface Stats(input: pulse[int]) {
             Button(\"Wrong\", on_press: rite() { input = false; })
         }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E201");
}

#[test]
fn pulse_write_outside_a_surface_event_is_rejected() {
    let result = report("rite work(input: pulse[int]) { input = 2; }");
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E407");
}

#[test]
fn passing_pulses_to_other_rites_keeps_their_cell_type() {
    let result = report(
        "rite consume(input: pulse[int]) -> int { return input + 1; }
         rite work() -> int { vessel p = pulse(2); return consume(p); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
}

#[test]
fn ui_spawn_permits_an_explicit_pulse_write() {
    let result = report(
        "graft std::ui;
         rite update(input: pulse[int]) { ui::spawn(rite() { input = input + 1; }); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
}

#[test]
fn nested_closure_in_ui_event_does_not_inherit_write_permission() {
    let result = report(
        "surface Stats(input: pulse[int]) {
             Button(\"Nested\", on_press: rite() {
                 vessel later = rite() { input = 1; };
             })
         }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E407");
}

#[test]
fn mutable_pulse_is_a_reactive_dependency() {
    let result = report(
        "surface Stats {
             vessel mut count = pulse(1);
             derived next: int = count + 1;
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

macro_rules! reactive_case {
    ($name:ident, $source:literal, $expected:expr) => {
        #[test]
        fn $name() {
            let result = report($source);
            let errors: Vec<_> = result
                .lesions
                .iter()
                .map(|lesion| lesion.code.as_str())
                .collect();
            assert_eq!(errors, $expected, "{:?}", result.lesions);
        }
    };
}

reactive_case!(
    boolean_pulse_works_in_a_condition,
    "surface View(flag: pulse[bool]) { derived label: str = if flag { \"on\" } else { \"off\" }; }",
    [] as [&str; 0]
);
reactive_case!(
    unary_negation_reads_the_payload,
    "surface View(amount: pulse[int]) { derived negative: int = -amount; }",
    [] as [&str; 0]
);
reactive_case!(
    logical_not_reads_the_payload,
    "surface View(flag: pulse[bool]) { derived hidden: bool = !flag; }",
    [] as [&str; 0]
);
reactive_case!(
    sum_of_two_pulses_reads_both_payloads,
    "surface View(a: pulse[int], b: pulse[int]) { derived total: int = a + b; }",
    [] as [&str; 0]
);
reactive_case!(
    pulse_payload_is_checked_when_passed_to_an_ordinary_argument,
    "rite add(x: int) -> int { return x + 1; } rite main(p: pulse[int]) -> int { return add(p); }",
    [] as [&str; 0]
);
reactive_case!(
    pulse_with_incompatible_payload_cannot_supply_argument,
    "rite add(x: int) -> int { return x + 1; } rite main(p: pulse[str]) -> int { return add(p); }",
    ["E201"]
);
reactive_case!(
    derived_allows_a_builtin_constructor,
    "surface View(p: pulse[int]) { derived out: Option[int] = Some(p + 1); }",
    [] as [&str; 0]
);
reactive_case!(derived_allows_an_enum_constructor,
    "tissue Choice { Number(int), } surface View(p: pulse[int]) { derived out: Choice = Choice::Number(p); }",
    [] as [&str; 0]);
reactive_case!(
    derived_disallows_exclusive_borrow_of_local,
    "surface View { vessel mut count = 1; derived bad: &mut int = &mut count; }",
    ["E403"]
);
reactive_case!(derived_disallows_exclusive_reference_read_through_a_field,
    "tissue Holder { data: &mut int, } surface View(model: Holder) { derived bad: int = *model.data; }",
    ["E403"]);
reactive_case!(
    pulse_write_in_an_element_property_is_not_an_event,
    "surface View(p: pulse[int]) { padding: p = 1; }",
    ["E407"]
);
reactive_case!(
    spawn_alias_retains_explicit_ui_write_context,
    "graft std::ui::spawn as schedule; rite work(p: pulse[int]) { schedule(rite() { p = 3; }); }",
    [] as [&str; 0]
);
reactive_case!(
    ordinary_callback_named_spawn_has_no_ui_write_context,
    "rite spawn(f: fn() -> void) { f(); } rite work(p: pulse[int]) { spawn(rite() { p = 3; }); }",
    ["E407"]
);
reactive_case!(
    spawn_rejects_a_callback_with_parameters,
    "graft std::ui; rite work() { ui::spawn(rite(value: int) {}); }",
    ["E201"]
);
reactive_case!(
    spawn_rejects_nonvoid_callback,
    "graft std::ui; rite work() { ui::spawn(rite() { 42 }); }",
    ["E201"]
);
reactive_case!(
    derived_nested_in_element_has_the_surface_scope,
    "surface View(p: pulse[int]) { Column() { derived present: bool = p > 0; } }",
    [] as [&str; 0]
);
