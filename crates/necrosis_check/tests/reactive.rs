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

reactive_case!(
    widget_properties_and_arguments_have_declared_types,
    "surface View { padding: false; Column(spacing: true) { Text(42) } }",
    ["E201", "E201", "E201"]
);
reactive_case!(
    viewport_condition_keeps_the_enclosing_widget,
    "surface View { Column() { when width < 600px { spacing: 8px; Text(\"Narrow\") } } }",
    [] as [&str; 0]
);
reactive_case!(
    responsive_guard_requires_a_boolean,
    "surface View { Column { when width { Text(\"Narrow\") } } }",
    ["E201"]
);
reactive_case!(
    ambient_initializer_matches_the_provider_type,
    "surface View { ambient scale: int = false { Text(\"Value\") } }",
    ["E201"]
);
reactive_case!(
    text_rejects_widget_children,
    "surface View { Text(\"Parent\") { Column() } }",
    ["E405"]
);
reactive_case!(
    text_requires_a_content_argument,
    "surface View { Text() }",
    ["E405"]
);
reactive_case!(
    ordinary_rites_cannot_be_used_as_children,
    "rite Compute() -> int { return 1; } surface View { Compute() }",
    ["E405"]
);
reactive_case!(
    custom_surfaces_are_valid_children,
    "surface Label {} surface View { Column() { Label() } }",
    [] as [&str; 0]
);
reactive_case!(
    custom_surface_accepts_forward_named_and_positional_arguments,
    "surface View { Column() { Label(bold: true, \"label\") } }
     surface Label(text: str, bold: bool) { Text(text) }",
    [] as [&str; 0]
);
reactive_case!(
    custom_surface_rejects_mistyped_arguments,
    "surface Label(text: str, bold: bool) { Text(text) }
     surface View { Label(false, bold: 1) }",
    ["E201", "E201"]
);
reactive_case!(
    custom_surface_requires_all_arguments,
    "surface Label(text: str, bold: bool) { Text(text) }
     surface View { Label(\"label\") }",
    ["E405"]
);
reactive_case!(
    custom_surface_rejects_duplicate_arguments,
    "surface Label(text: str) { Text(text) }
     surface View { Label(\"label\", text: \"again\") }",
    ["E405"]
);
reactive_case!(
    custom_surface_rejects_duplicate_parameter_declarations,
    "surface Label(text: str, text: bool) {}",
    ["E405"]
);
reactive_case!(
    custom_surface_rejects_excess_arguments,
    "surface Label(text: str) { Text(text) }
     surface View { Label(\"label\", false) }",
    ["E405"]
);
reactive_case!(
    custom_surface_parameter_can_receive_a_pulse,
    "surface View(label: pulse[str]) { Label(label, label) }
     surface Label(text: str, reactive: pulse[str]) { Text(text) Text(reactive) }",
    [] as [&str; 0]
);

#[test]
fn unknown_surface_parameter_has_a_prognosis() {
    let result = report(
        "surface Label(text: str) { Text(text) }
         surface View { Label(\"label\", tex: false) }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E405");
    assert_eq!(lesion.prognosis.as_deref(), Some("did you mean `text`?"));
}

reactive_case!(
    show_accepts_a_zero_argument_constructor_and_a_constructed_surface,
    "graft std::ui;
     surface View {}
     surface Label(text: str) { Text(text) }
     rite main() { ui::show(View); ui::show(Label(\"Hi\")); }",
    [] as [&str; 0]
);
reactive_case!(
    show_rejects_an_unapplied_constructor_that_requires_arguments,
    "graft std::ui; surface Label(text: str) { Text(text) }
     rite main() { ui::show(Label); }",
    ["E201"]
);
reactive_case!(
    show_rejects_an_ordinary_value,
    "graft std::ui; rite main() { ui::show(42); }",
    ["E201"]
);
reactive_case!(
    constructing_a_surface_in_a_rite_checks_its_arguments,
    "graft std::ui; surface Label(text: str) { Text(text) }
     rite main() { ui::show(Label(false)); }",
    ["E201"]
);
reactive_case!(
    widget_rejects_a_duplicate_argument,
    "surface View { Button(\"Label\", label: \"Second\") }",
    ["E405"]
);
reactive_case!(
    button_event_requires_a_parameterless_callback,
    "surface View { Button(\"Label\", on_press: rite(value: int) {}) }",
    ["E201"]
);
reactive_case!(
    ambient_context_flows_through_widget_properties,
    "tissue Scheme { foreground: color, }
     surface View(theme: Scheme) {
         ambient scheme: Scheme = theme { Text(\"Label\") { color: ambient(scheme).foreground } }
     }",
    [] as [&str; 0]
);
reactive_case!(
    widget_property_checks_the_type_read_from_ambient,
    "surface View {
        ambient scheme: length = 8px { Text(\"Label\") { color: ambient(scheme) } }
    }",
    ["E201"]
);
reactive_case!(
    ambient_lookup_uses_nearest_provider_inside_nested_regions,
    "surface View {
        ambient scheme: color = #112233 {
            ambient scheme: length = 8px { derived gap: length = ambient(scheme); }
            derived shade: color = ambient(scheme);
        }
    }",
    [] as [&str; 0]
);
reactive_case!(
    local_vessel_is_not_an_ambient_provider,
    "surface View { vessel scheme = #112233; derived shade: color = ambient(scheme); }",
    ["E406"]
);
reactive_case!(
    derived_cannot_read_an_exclusive_reference_through_ambient,
    "surface View(input: &mut int) {
        ambient shared: &mut int = input { derived reference: &mut int = ambient(shared); }
    }",
    ["E403"]
);
reactive_case!(
    ambient_provider_does_not_leak_to_siblings,
    "surface View {
        ambient scheme: color = #112233 { derived inside: color = ambient(scheme); }
        derived outside: color = ambient(scheme);
    }",
    ["E406"]
);

#[test]
fn misspelled_widget_property_suggests_the_valid_name() {
    let result = report("surface View { Text(\"Label\") { colour: #112233 } }");
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E405");
    assert!(lesion.prognosis.as_deref().unwrap().contains("`color`"));
}

#[test]
fn text_interpolation_checks_names_fields_and_braces() {
    for (template, code) in [
        ("{missing}", "E101"),
        ("{model.missing}", "E206"),
        ("{model.count", "E201"),
        ("{}", "E201"),
    ] {
        let result = report(&format!(
            "tissue Counter {{ count: pulse[int], }}
             surface Stats(model: Counter) {{ Text(\"{template}\") }}"
        ));
        assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
        assert_eq!(
            result.lesions[0].code, code,
            "{template}: {:?}",
            result.lesions
        );
    }
}

#[test]
fn interpolation_applies_only_to_builtin_text_contents() {
    let result = report(
        r#"
        surface Text(label: str) {}
        surface Card {
            Text("{missing}")
            Button("{missing}")
        }
        rite message() -> str { return "{missing}"; }
        "#,
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

reactive_case!(
    ambient_reaches_forward_declared_child_and_grandchild,
    "tissue Theme { ink: color, }
     surface Root(theme: Theme) {
         ambient theme: Theme = theme { Column { Middle() } }
     }
     surface Leaf { Text(\"Leaf\") { color: ambient(theme).ink } }
     surface Middle { Leaf() }",
    [] as [&str; 0]
);
reactive_case!(
    ambient_at_child_use_shadows_inherited_provider,
    "surface Leaf { derived ink: color = ambient(theme); }
     surface Middle { ambient theme: color = #112233 { Leaf() } }
     surface Root { ambient theme: int = 3 { Middle() } }",
    [] as [&str; 0]
);
reactive_case!(
    ambient_allows_distinct_providers_of_the_same_type,
    "surface Leaf { derived ink: color = ambient(theme); }
     surface Light { ambient theme: color = #FFFFFF { Leaf() } }
     surface Dark { ambient theme: color = #111111 { Leaf() } }",
    [] as [&str; 0]
);
reactive_case!(
    ambient_rejects_conflicting_provider_types_across_instances,
    "surface Leaf { derived ink: color = ambient(theme); }
     surface Light { ambient theme: color = #FFFFFF { Leaf() } }
     surface Other { ambient theme: int = 0 { Leaf() } }",
    ["E406"]
);
reactive_case!(
    ambient_requires_a_provider_on_every_path,
    "surface Leaf { derived ink: color = ambient(theme); }
     surface Middle { Leaf() }
     surface Root { ambient theme: color = #FFFFFF { Middle() } Middle() }",
    ["E406"]
);
reactive_case!(
    ambient_does_not_cover_a_standalone_surface_constructor,
    "graft std::ui;
     surface Leaf { derived ink: color = ambient(theme); }
     surface Root { ambient theme: color = #FFFFFF { Leaf() } }
     rite main() { ui::show(Leaf); }",
    ["E406"]
);
