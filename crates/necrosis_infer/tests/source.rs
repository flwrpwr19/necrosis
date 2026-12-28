use necrosis_diags::FileId;
use necrosis_infer::{infer, Inferred, Ty};
use necrosis_resolve::{query::Database, Module, Target};

fn check(sources: &[(&str, &str)]) -> (Inferred, Target) {
    let mut db = Database::default();
    let mut modules = Vec::new();
    for (index, (name, source)) in sources.iter().enumerate() {
        let file = FileId(u32::try_from(index).unwrap());
        db.set_source(file, source);
        modules.push(Module::new(file, [*name]));
    }
    let resolved = db.resolve(&modules);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let main = resolved.exports(FileId(0))["main"];
    (infer(&resolved), main)
}

#[test]
fn infers_compound_literals_and_reads_local_bindings() {
    let (typed, main) = check(&[("app", "expose rite main() -> ([int; 2], bool) { vessel numbers = [1, 2]; return (numbers, true); }")]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
    let Target::Symbol(main) = main else {
        panic!("expected rite");
    };
    assert_eq!(
        typed.symbol(main),
        Some(&Ty::Function(
            vec![],
            Box::new(Ty::Tuple(vec![Ty::Array(Box::new(Ty::Int), 2), Ty::Bool]))
        ))
    );
}

#[test]
fn reports_binding_type_mismatch_and_checks_later_statements() {
    let src = "expose rite main() { vessel count: int = \"wrong\"; vessel enabled: bool = 2; }";
    let (typed, _) = check(&[("app", src)]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E201");
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `int`, found `str`"
    );
    let span = typed.lesions[0].span;
    assert_eq!(
        &src[span.start as usize..span.end as usize],
        "vessel count: int = \"wrong\";"
    );
}

#[test]
fn imported_calls_use_the_exported_signature() {
    let (typed, _) = check(&[
        (
            "app",
            "graft math::convert as f; expose rite main() -> bool { return f(1); }",
        ),
        (
            "math",
            "expose rite convert(n: int) -> bool { return true; }",
        ),
    ]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
    let (rejected, _) = check(&[
        (
            "app",
            "graft math::convert as f; expose rite main() -> bool { return f(\"bad\"); }",
        ),
        (
            "math",
            "expose rite convert(n: int) -> bool { return true; }",
        ),
    ]);
    assert_eq!(rejected.lesions.len(), 1, "{:?}", rejected.lesions);
    assert_eq!(rejected.lesions[0].code, "E201");
    assert_eq!(rejected.lesions[0].reckoning[0].file, FileId(1));
}

#[test]
fn pulse_constructor_infers_the_contained_type() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> pulse[int] { return pulse(0); }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn deferred_shadowing_does_not_reuse_the_outer_type() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(input: str) {
             vessel value = 1;
             if true { vessel value = input.unknown_method(); vessel result: str = value; }
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(!typed.deferred.is_empty());
}

#[test]
fn upstream_errors_are_retained() {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, "rite f() { missing; }");
    let project = db.resolve(&[Module::new(file, ["app"])]);
    assert_eq!(infer(&project).lesions[0].code, "E101");
}

#[test]
fn immutable_values_generalize_but_mutable_values_share_one_type() {
    let program = |modifier| {
        format!(
            "expose rite main() {{
             vessel {modifier}empty = [];
             vessel ints: [int; 0] = empty;
             vessel strings: [str; 0] = empty;
         }}"
        )
    };
    let (immutable, _) = check(&[("app", &program(""))]);
    assert!(immutable.lesions.is_empty(), "{:?}", immutable.lesions);
    assert!(immutable.deferred.is_empty());

    let (mutable, _) = check(&[("app", &program("mut "))]);
    assert_eq!(mutable.lesions.len(), 1, "{:?}", mutable.lesions);
    assert_eq!(
        mutable.lesions[0].message,
        "mismatched tissue: expected `str`, found `int`"
    );
}

#[test]
fn return_types_and_conditions_are_checked() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> int { if 1 { return false; } return 0; }",
    )]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `bool`, found `int`"
    );
    assert_eq!(
        typed.lesions[1].message,
        "mismatched tissue: expected `int`, found `bool`"
    );
}

#[test]
fn generic_rites_instantiate_at_each_call_across_imports() {
    let (typed, _) = check(&[
        ("app", "graft identity::id; expose rite main() -> (int, str) { return (id(1), id(\"hello\")); }"),
        ("identity", "expose rite id[T](value: T) -> T { vessel copy: T = value; return copy; }"),
    ]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn generic_body_must_work_for_any_parameter() {
    let (typed, _) = check(&[("app", "expose rite main[T](value: T) -> T { return 1; }")]);
    assert_eq!(typed.lesions.len(), 1);
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `T`, found `int`"
    );
}

#[test]
fn repeated_generic_parameters_agree_within_one_call() {
    let (typed, _) = check(&[(
        "app",
        "rite first[T](left: T, right: T) -> T { return left; }
         expose rite main() -> int { return first(1, \"wrong\"); }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `int`, found `str`"
    );
}

#[test]
fn immutable_alias_of_a_generic_rite_keeps_its_polymorphism() {
    let (typed, _) = check(&[(
        "app",
        "rite id[T](value: T) -> T { return value; }
         expose rite main() -> (int, str) {
             vessel local = id;
             return (local(1), local(\"text\"));
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(96))]
    #[test]
    fn stripping_binding_annotations_preserves_inferred_types(
        numbers in proptest::collection::vec(0_i16..1000, 1..8),
        enabled in proptest::bool::ANY,
    ) {
        let annotation = format!("([int; {}], bool)", numbers.len());
        let value = format!("({numbers:?}, {enabled})");
        let (annotated, annotated_symbol) =
            check(&[("app", &format!("expose vessel main: {annotation} = {value};"))]);
        let (inferred, inferred_symbol) =
            check(&[("app", &format!("expose vessel main = {value};"))]);
        proptest::prop_assert!(annotated.lesions.is_empty() && annotated.deferred.is_empty());
        proptest::prop_assert!(inferred.lesions.is_empty() && inferred.deferred.is_empty());
        let (Target::Symbol(annotated_symbol), Target::Symbol(inferred_symbol)) =
            (annotated_symbol, inferred_symbol) else { panic!("expected vessels"); };
        proptest::prop_assert_eq!(annotated.symbol(annotated_symbol), inferred.symbol(inferred_symbol));
    }
}

#[test]
fn infers_arithmetic_comparison_and_boolean_operators() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> bool { return !(2 + 3 * 4 < 7) && (1.0 / 2.0 >= 0.0); }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn rejects_mixed_arithmetic_and_non_numeric_operands() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() { vessel mixed = 1 + 2.0; vessel invalid = true - false; }",
    )]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert!(typed.lesions.iter().all(|lesion| lesion.code == "E201"));
}

#[test]
fn concatenates_strings_and_vectors() {
    let (typed, _) = check(&[(
        "app",
        "graft std::collections::Vec;
         expose rite main(left: Vec[int], right: Vec[int]) -> (str, Vec[int]) {
             return (\"hello\" ++ \"!\", left ++ right);
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn ranges_are_first_class_and_slice_arrays() {
    let (typed, main) = check(&[(
        "app",
        "expose vessel main = 0..=4;
         rite tail(nums: [int; 4]) -> &[int] { return &nums[1..4]; }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
    let Target::Symbol(main) = main else {
        panic!("expected vessel");
    };
    assert_eq!(
        typed.symbol(main).map(ToString::to_string).as_deref(),
        Some("range[int]")
    );
}

#[test]
fn assignment_checks_the_destination_type_and_rejects_non_places() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() { vessel mut n = 1; n = 2; n = \"wrong\"; 1 = 2; }",
    )]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn loops_bind_range_items_and_range_endpoints_are_integers() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() {
             vessel mut total = 0;
             for n in 0..=4 { total = total + n; }
             vessel invalid = 0..true;
         }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `int`, found `bool`"
    );
    assert!(typed.deferred.is_empty());
}

#[test]
fn vector_constructor_and_concat_share_element_types() {
    let (typed, _) = check(&[(
        "app",
        "graft std::collections::Vec;
         expose rite main(input: Vec[int]) -> Vec[int] { return Vec::new() ++ input; }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn assignment_to_an_immutable_binding_reports_its_declaration() {
    let (typed, _) = check(&[("app", "expose rite main() { vessel count = 1; count = 2; }")]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(
        typed.lesions[0].message,
        "cannot assign to immutable name `count`"
    );
    assert_eq!(typed.lesions[0].reckoning.len(), 1);
}

#[test]
fn closures_distinguish_tail_values_from_statements() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> int {
             vessel read: fn(int) -> int = rite(n: int) { n };
             vessel discard: fn(int) -> void = rite(n: int) { n; };
             discard(0);
             return read(42);
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn if_expressions_check_branches_and_ignore_exiting_paths() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(enabled: bool) -> int {
             return if enabled { return 1; } else if false { 2 } else { 3 };
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);

    let (invalid, _) = check(&[(
        "app",
        "expose rite main(enabled: bool) -> int { return if enabled { 1 } else { false }; }",
    )]);
    assert_eq!(invalid.lesions.len(), 1, "{:?}", invalid.lesions);
    assert_eq!(
        invalid.lesions[0].message,
        "mismatched tissue: expected `int`, found `bool`"
    );
}

#[test]
fn explicit_return_in_a_closure_is_local_to_the_closure() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> bool {
             vessel compute: fn() -> int = rite() { return 10; };
             compute();
             return true;
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn checks_return_on_every_reachable_path_when_body_is_supported() {
    let (complete, _) = check(&[(
        "app",
        "expose rite main(enabled: bool) -> int { if enabled { return 1; } else { return 2; } }",
    )]);
    assert!(complete.lesions.is_empty(), "{:?}", complete.lesions);

    let (incomplete, _) = check(&[(
        "app",
        "expose rite main(enabled: bool) -> int { if enabled { return 1; } }",
    )]);
    assert_eq!(incomplete.lesions.len(), 1, "{:?}", incomplete.lesions);
    assert_eq!(
        incomplete.lesions[0].message,
        "mismatched tissue: expected `int`, found `void`"
    );
}

#[test]
fn block_tail_can_refer_to_a_binding_in_its_block() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> int { return { vessel answer = 42; answer }; }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn match_binds_payloads_and_combines_arm_types() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(input: Option[int]) -> int {
             return match input { Some(value) => value, None => 0, };
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn match_checks_payload_arity_and_incompatible_arm_types() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(input: Option[int]) -> int {
             vessel wrong_arity = match input { Some(a, b) => a, None => 0, };
             return match input { Some(value) => value, None => false, };
         }",
    )]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert!(typed.lesions[0]
        .message
        .contains("expects one payload pattern"));
    assert_eq!(
        typed.lesions[1].message,
        "mismatched tissue: expected `int`, found `bool`"
    );
}

#[test]
fn try_preserves_payload_and_checks_the_propagated_error() {
    let valid = "expose rite main(input: Result[int, str]) -> Result[bool, str] {
        vessel value: int = input?;
        return Ok(value > 0);
    }";
    let (typed, _) = check(&[("app", valid)]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());

    let invalid = valid.replace("Result[bool, str]", "Result[bool, int]");
    let (typed, _) = check(&[("app", &invalid)]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `int`, found `str`"
    );
}

#[test]
fn exhaustive_match_with_early_returns_has_no_fallthrough() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(input: Result[int, str]) -> Result {
             match input { Ok(n) => return Ok(n), Err(e) => return Err(e), }
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn option_propagation_requires_an_option_return() {
    let (valid, _) = check(&[(
        "app",
        "expose rite main(input: Option[int]) -> Option[bool] { return Some(input? > 0); }",
    )]);
    assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);
    assert!(valid.deferred.is_empty());

    let (invalid, _) = check(&[(
        "app",
        "expose rite main(input: Option[int]) -> int { return input?; }",
    )]);
    assert_eq!(invalid.lesions.len(), 1, "{:?}", invalid.lesions);
    assert!(invalid.lesions[0]
        .message
        .contains("expected `int`, found `Option["));
}

#[test]
fn incomplete_match_coverage_reports_the_missing_pattern() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(input: Option[int]) -> int {
             return match input { Some(0) => 0, None => 1, };
         }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E401");
    assert!(typed.lesions[0].message.contains("Some(1)"));
    assert!(typed.deferred.is_empty());
}

#[test]
fn record_constructors_infer_generic_fields_and_field_reads() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> int {
             vessel record: Envelope[int] = Envelope { value: 42 };
             return record.value;
         }
         tissue Envelope[T] { value: T, }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn imported_types_keep_identity_and_field_types_across_tomes() {
    let (typed, _) = check(&[
        ("app", "graft model::Counter as Count; expose rite main(input: &Count) -> int { return input.value; }"),
        ("model", "expose tissue Counter { value: int, }"),
    ]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn record_errors_point_to_the_bad_value_or_field() {
    let (typed, _) = check(&[(
        "app",
        "tissue Counter { value: int, }
         expose rite main(input: Counter) {
             vessel wrong = Counter { value: false };
             vessel empty = Counter {};
             vessel unknown = Counter { value: 0, typo: 1 };
             vessel duplicate = Counter { value: 0, value: 1 };
             input.missing;
         }",
    )]);
    assert_eq!(
        typed
            .lesions
            .iter()
            .map(|lesion| lesion.code.as_str())
            .collect::<Vec<_>>(),
        ["E201", "E205", "E206", "E201", "E206"]
    );
    let messages: Vec<_> = typed
        .lesions
        .iter()
        .map(|lesion| lesion.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "mismatched tissue: expected `int`, found `bool`",
            "missing field `value` in `Counter`",
            "unknown field `typo` on `Counter`",
            "field `value` is initialized more than once",
            "unknown field `missing` on `Counter`",
        ]
    );
    assert!(typed
        .lesions
        .iter()
        .all(|lesion| !lesion.reckoning.is_empty()));
}

#[test]
fn named_tissues_require_the_declared_number_of_arguments() {
    let (typed, _) = check(&[(
        "app",
        "tissue Boxed[T] { value: T, }
         expose rite main(item: Boxed) {}",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert!(typed.lesions[0].message.contains("expects 1 type argument"));
}

#[test]
fn nested_record_fields_preserve_declared_type_arguments() {
    let (typed, _) = check(&[(
        "app",
        "tissue Container[T] { inner: Inner[T], }
         tissue Inner[T] { item: T, }
         expose rite main() -> bool {
             vessel nested = Container { inner: Inner { item: true } };
             return nested.inner.item;
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn records_with_the_same_fields_have_distinct_types() {
    let (typed, _) = check(&[(
        "app",
        "tissue Left { value: int, } tissue Right { value: int, }
         expose rite main() -> Left { return Right { value: 1 }; }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E201");
}

#[test]
fn compound_assignments_check_fields_indexes_and_dereferences() {
    let (typed, _) = check(&[(
        "app",
        "tissue Model { values: [int; 2], }
         expose rite main(target: &mut int) -> int {
             vessel mut model = Model { values: [1, 2] };
             model.values[1] = 42;
             *target = model.values[1];
             return *target;
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn compound_writes_respect_mutability_and_shared_references() {
    let (typed, _) = check(&[(
        "app",
        "tissue Model { count: int, }
         expose rite main(shared: &Model, unique: &mut Model, nested: & &mut Model) {
             unique.count = 1;
             shared.count = 2;
             nested.count = 3;
             vessel frozen = Model { count: 0 };
             frozen.count = 4;
         }",
    )]);
    assert_eq!(typed.lesions.len(), 3, "{:?}", typed.lesions);
    assert!(typed
        .lesions
        .iter()
        .all(|lesion| !lesion.reckoning.is_empty()));
    assert!(typed.deferred.is_empty());
}

#[test]
fn mutable_reference_cannot_be_created_from_an_immutable_place() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() { vessel frozen = [1, 2]; vessel invalid = &mut frozen[0]; }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert!(typed.lesions[0]
        .message
        .contains("cannot borrow this place mutably"));
}

#[test]
fn compound_writes_check_value_type_and_index_type() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(values: &mut [int]) {
             values[0] = true;
             values[false] = 1;
         }",
    )]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert!(typed
        .lesions
        .iter()
        .all(|lesion| lesion.message == "mismatched tissue: expected `int`, found `bool`"));
}

#[test]
fn borrowing_a_fixed_array_can_supply_a_slice_parameter() {
    let (typed, _) = check(&[(
        "app",
        "rite first[T](items: &[T]) -> T { return items[0]; }
         expose rite main() -> int {
             vessel values = [1, 2];
             return first(&values);
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn slice_coercion_does_not_change_fixed_array_types() {
    let (typed, _) = check(&[(
        "app",
        "rite fixed(items: &[int; 4]) {}
         expose rite main() { vessel values = [1, 2]; fixed(&values); }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `[int; 4]`, found `[int; 2]`"
    );
}

macro_rules! rejects_tissue {
    ($test:ident, $src:literal, $diagnostic:literal) => {
        #[test]
        fn $test() {
            let (typed, _) = check(&[("app", $src)]);
            assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
            assert_eq!(typed.lesions[0].code, "E201");
            assert!(
                typed.lesions[0].message.contains($diagnostic),
                "{}",
                typed.lesions[0].message
            );
        }
    };
}

rejects_tissue!(
    calling_a_non_function,
    "expose rite main() { vessel value = 3; value(); }",
    "found `int`"
);
rejects_tissue!(
    function_call_with_wrong_arity,
    "rite helper(a: int, b: int) {} expose rite main() { helper(1); }",
    "expected `fn(int, int)"
);
rejects_tissue!(
    array_elements_must_share_a_type,
    "expose rite main() { vessel array = [1, false]; }",
    "expected `int`, found `bool`"
);
rejects_tissue!(
    tuple_fields_are_checked_positionally,
    "expose rite main() -> (bool, int) { return (true, \"wrong\"); }",
    "expected `int`, found `str`"
);
rejects_tissue!(
    invalid_boolean_negation,
    "expose rite main() { vessel x = !1; }",
    "expected `bool`, found `int`"
);
rejects_tissue!(
    invalid_numeric_negation,
    "expose rite main() { vessel x = -true; }",
    "requires int or float"
);
rejects_tissue!(
    invalid_scalar_concat,
    "expose rite main() { vessel x = 1 ++ 2; }",
    "requires strings or vectors"
);
rejects_tissue!(
    invalid_ordering,
    "expose rite main() { vessel x = false < true; }",
    "requires comparable ordered tissues"
);
rejects_tissue!(
    invalid_scalar_index,
    "expose rite main() { vessel x = true[0]; }",
    "cannot index tissue `bool`"
);
rejects_tissue!(
    invalid_dereference,
    "expose rite main() { vessel x = *42; }",
    "cannot dereference tissue `int`"
);
rejects_tissue!(
    assigning_through_const_binding_deref,
    "expose rite main() { vessel value = ~1; *value = 2; }",
    "cannot assign to an immutable place"
);
rejects_tissue!(
    replacing_a_whole_slice,
    "expose rite main(values: &mut [int]) { *values = values[0..1]; }",
    "cannot assign to a whole slice"
);
rejects_tissue!(
    invalid_result_payload,
    "expose rite main() -> Result[int, bool] { return Err(\"oops\"); }",
    "expected `bool`, found `str`"
);
rejects_tissue!(
    invalid_match_literal,
    "expose rite main(input: Option[int]) -> int { return match input { Some(false) => 0, _ => 1, }; }",
    "expected `int`, found `bool`"
);
rejects_tissue!(
    duplicate_record_fields,
    "tissue Record { value: int, value: int, } expose rite main() {}",
    "declared more than once"
);
rejects_tissue!(
    record_constructor_requires_a_tissue,
    "rite other() {} expose rite main() { vessel value = other {}; }",
    "is not a record tissue"
);
rejects_tissue!(
    core_io_does_not_accept_non_string_paths,
    "expose rite main() { std::io::read_to_string(false); }",
    "expected `str`, found `bool`"
);
rejects_tissue!(
    no_returning_a_value_from_void_rite,
    "expose rite main() { return 7; }",
    "expected `void`, found `int`"
);

#[test]
fn function_type_aliases_resolve_across_tomes() {
    let (typed, _) = check(&[
        (
            "app",
            "graft math::BinaryOp as Op; rite add(x: int, y: int) -> int { return x + y; }
                 expose rite main() -> int { vessel operation: Op = add; return operation(1, 2); }",
        ),
        ("math", "expose tissue BinaryOp = fn(int, int) -> int;"),
    ]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn type_alias_cycles_report_one_diagnostic() {
    let (typed, _) = check(&[(
        "app",
        "tissue First = Second; tissue Second = First; expose rite main() {}",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E201");
    assert!(typed.lesions[0].message.contains("recursive tissue alias"));
}

#[test]
fn owned_values_can_be_borrowed_as_their_inner_type() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() {
             vessel mut owner = ~\"hello\";
             vessel view: &str = &owner;
             vessel edit: &mut str = &mut owner;
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn aliases_reject_exponentially_expanding_types() {
    use std::fmt::Write as _;

    let mut src = String::from("tissue A0 = int; expose rite main() {}");
    for index in 1..20 {
        let previous = index - 1;
        write!(src, "tissue A{index} = (A{previous}, A{previous});").unwrap();
    }
    let (typed, _) = check(&[("app", &src)]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert!(typed.lesions[0].message.contains("oversized type"));
}

#[test]
fn generic_enum_constructors_infer_their_payload_types() {
    let (typed, _) = check(&[(
        "app",
        "tissue Message[T] { Item(T), End, }
         expose rite main() -> Message[int] { return Message::Item(42); }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn imported_enum_variants_have_nominal_types() {
    let (typed, _) = check(&[
        (
            "app",
            "graft model::Status; graft model::Status::Ready as Done;
                 expose rite main() -> Status { return Done; }",
        ),
        ("model", "expose tissue Status { Ready, Error(str), }"),
    ]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn bad_variant_payloads_report_the_constructor_site() {
    let (typed, _) = check(&[(
        "app",
        "tissue Event { Click(int, int), Closed, }
         expose rite main() -> Event { return Event::Click(1, false); }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(
        typed.lesions[0].message,
        "mismatched tissue: expected `int`, found `bool`"
    );
    assert_eq!(typed.lesions[0].reckoning.len(), 1);
}

#[test]
fn builtin_variants_can_be_qualified() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main() -> Result[Option[int], str] { return Result::Ok(Option::Some(42)); }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty());
}

#[test]
fn enum_match_checks_payload_bindings_and_unit_variants() {
    let (typed, _) = check(&[
        (
            "app",
            "graft model::Message; graft model::Message::End as Done;
                 expose rite main(m: Message[int]) -> int {
                     return match m { Message::Item(value) => value, Done => 0, };
                 }",
        ),
        ("model", "expose tissue Message[T] { Item(T), End, }"),
    ]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn enum_pattern_cannot_match_a_different_tissue_with_the_same_payload() {
    let (typed, _) = check(&[(
        "app",
        "tissue First { Item(int), } tissue Second { Item(int), }
         expose rite main(m: First) -> int { return match m { Second::Item(value) => value, }; }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E201");
}

#[test]
fn builtin_qualified_patterns_cover_the_same_cases_as_bare_patterns() {
    let (typed, _) = check(&[(
        "app",
        "expose rite main(value: Option[int]) -> int {
             return match value { Option::Some(n) => n, Option::None => 0, };
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn cannot_derive_copy_for_owned_fields_or_mutable_reference_payloads() {
    let (typed, _) = check(&[(
        "app",
        "tissue Message { text: ~str, }
         derive Copy for Message;
         tissue Event { Write(&mut int), Done, }
         derive Copy for Event;
         expose rite main() {}",
    )]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert!(typed
        .lesions
        .iter()
        .all(|lesion| lesion.code == "E202" && lesion.reckoning.len() == 1));
}

#[test]
fn record_layout_preserves_declaration_order_and_specializes_types() {
    let (typed, main) = check(&[(
        "app",
        "tissue Record[T] { z: T, a: bool, }
         expose vessel main: Record[int] = Record { a: false, z: 42 };",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    let Target::Symbol(main) = main else {
        panic!("expected vessel");
    };
    let layout = typed.fields(typed.symbol(main).unwrap()).unwrap();
    assert_eq!(layout, [("z".into(), Ty::Int), ("a".into(), Ty::Bool)]);
}

#[test]
fn copy_derivation_rejects_foreign_tissues_and_cyclic_copy_dependencies() {
    let (typed, _) = check(&[
        (
            "app",
            "graft lib::Foreign; derive Copy for Foreign;
                 tissue Node { next: Node, } derive Copy for Node; expose rite main() {}",
        ),
        ("lib", "expose tissue Foreign { n: int, }"),
    ]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert!(typed.lesions.iter().all(|lesion| lesion.code == "E202"));
}

#[test]
fn duplicate_copy_derivations_point_to_the_original() {
    let (typed, _) = check(&[(
        "app",
        "tissue Point { x: int, } derive Copy for Point; derive Copy for Point; expose rite main() {}",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].message, "duplicate Copy derivation");
    assert_eq!(typed.lesions[0].reckoning.len(), 1);
}

#[test]
fn checks_inherent_method_bodies_and_calls_across_impl_blocks() {
    let (typed, _) = check(&[(
        "app",
        "tissue Counter { count: int, }
         expose rite main(counter: Counter) -> int {
             vessel mut copy = counter.duplicate();
             copy.add(2);
             vessel reference = &mut copy;
             reference.add(3);
             return reference.read();
         }
         impl Counter {
             rite duplicate(&self) -> Self {
                 return Counter { count: self.read() };
             }
             rite add(&mut self, delta: int) { self.count = self.count + delta; }
         }
         impl Counter {
             rite read(&self) -> int { return self.count; }
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn diagnoses_inherent_method_body_and_call_type_mismatches() {
    let (typed, _) = check(&[(
        "app",
        "tissue Counter { count: int, }
         impl Counter {
             rite wrong(&self) -> bool { return self.count; }
             rite add(&mut self, delta: int) { self.count = delta; }
         }
         expose rite main(counter: &mut Counter) { counter.add(true); }",
    )]);
    assert_eq!(typed.lesions.len(), 2, "{:?}", typed.lesions);
    assert!(typed.lesions.iter().all(|lesion| lesion.code == "E201"));
    assert_eq!(typed.lesions[1].reckoning.len(), 1);
}

#[test]
fn mutable_and_consuming_receivers_respect_access() {
    let (typed, _) = check(&[(
        "app",
        "tissue Counter { count: int, }
         impl Counter {
             rite reset(&mut self) { self.count = 0; }
             rite consume(self) -> int { return self.count; }
         }
         expose rite main(value: Counter, shared: &Counter) {
             value.reset();
             shared.reset();
             shared.consume();
         }",
    )]);
    assert_eq!(typed.lesions.len(), 3, "{:?}", typed.lesions);
    for lesion in &typed.lesions[..2] {
        assert!(lesion.message.contains("mutable receiver"));
        assert_eq!(lesion.reckoning.len(), 1);
    }
    assert_eq!(typed.lesions[2].code, "E201");
}

#[test]
fn duplicate_inherent_methods_are_rejected_across_blocks() {
    let (typed, _) = check(&[(
        "app",
        "tissue Counter { count: int, }
         impl Counter { rite read(&self) -> int { return self.count; } }
         impl Counter { rite read(self) -> bool { return true; } }
         expose rite main() {}",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E210");
    assert_eq!(typed.lesions[0].reckoning.len(), 1);
}

#[test]
fn generic_inherent_method_uses_receiver_types_at_each_call() {
    let (typed, _) = check(&[(
        "app",
        "tissue Cell[T] { value: T, }
         impl[Item] Cell[Item] {
             rite get(&self) -> Item { return self.value; }
             rite set(&mut self, value: Item) { self.value = value; }
             rite replace(self, value: Item) -> Self { return Cell { value: value }; }
             rite copy_value(&self) -> Item { return self.get(); }
         }
         expose rite main() -> (int, bool) {
             vessel mut count = Cell { value: 1 };
             count.set(42);
             vessel flag = Cell { value: true };
             return (count.copy_value(), flag.replace(false).get());
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn generic_inherent_method_rejects_argument_with_different_tissue() {
    let (typed, _) = check(&[(
        "app",
        "tissue Cell[T] { value: T, }
         impl[Item] Cell[Item] {
             rite set(&mut self, value: Item) { self.value = value; }
         }
         expose rite main(cell: &mut Cell[int]) { cell.set(false); }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E201");
    assert_eq!(typed.lesions[0].reckoning.len(), 1);
}

#[test]
fn generic_inherent_method_keeps_impl_argument_positions() {
    let (typed, _) = check(&[(
        "app",
        "tissue Pair[L, R] { left: L, right: R, }
         tissue Alias[L, R] = Pair[L, R];
         impl[Right, Left] Alias[Left, Right] {
             rite second(&self) -> Right { return self.right; }
         }
         expose rite main(pair: Pair[int, bool]) -> bool { return pair.second(); }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn generic_inherent_method_body_cannot_assume_a_concrete_type() {
    let (typed, _) = check(&[(
        "app",
        "tissue Cell[T] { value: T, }
         impl[Item] Cell[Item] {
             rite get(&self) -> Item { return 1; }
         }
         expose rite main() {}",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E201");
}

#[test]
fn inherent_method_generics_are_inferred_independently_at_each_call() {
    let (typed, _) = check(&[(
        "app",
        "tissue Cell[T] { value: T, }
         impl[Item] Cell[Item] {
             rite pair[Other](&self, value: Other) -> (Item, Other) {
                 return (self.value, value);
             }
             rite echo[Item](&self, value: Item) -> Item { return value; }
         }
         expose rite main(cell: Cell[int]) -> ((int, bool), (int, str), bool) {
             return (cell.pair(true), cell.pair(\"text\"), cell.echo(false));
         }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn inherent_method_generics_enforce_consistency_within_a_call() {
    let (typed, _) = check(&[(
        "app",
        "tissue Cell { value: int, }
         impl Cell { rite same[T](&self, left: T, right: T) -> T { return left; } }
         expose rite main(cell: Cell) { cell.same(1, true); }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E201");
    assert_eq!(typed.lesions[0].reckoning.len(), 1);
}

#[test]
fn specialized_inherent_method_is_unavailable_on_another_instantiation() {
    let (typed, _) = check(&[(
        "app",
        "tissue Cell[T] { value: T, }
         impl Cell[int] { rite get(&self) -> int { return self.value; } }
         expose rite main(cell: Cell[bool]) { cell.get(); }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert_eq!(typed.deferred.len(), 1, "{:?}", typed.deferred);
}

#[test]
fn concrete_graft_dispatch_checks_imported_contracts_and_self() {
    let (typed, _) = check(&[
        (
            "app",
            "graft contract::Snapshot;
             tissue Counter { value: int, }
             expose rite main(counter: Counter) -> int { return counter.snapshot(2).value; }
             impl Snapshot for Counter {
                 rite snapshot(&self, increment: int) -> Self {
                     return Counter { value: self.value + increment };
                 }
             }",
        ),
        (
            "contract",
            "expose graft Snapshot { rite snapshot(&self, n: int) -> Self; }",
        ),
    ]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn inherent_method_takes_precedence_over_concrete_graft() {
    let (typed, _) = check(&[(
        "app",
        "tissue State { count: int, }
         graft Inspect { rite read(&self) -> int; }
         impl Inspect for State { rite read(&self) -> int { return self.count; } }
         impl State { rite read(&self) -> bool { return true; } }
         expose rite main(state: State) -> bool { return state.read(); }",
    )]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    assert!(typed.deferred.is_empty(), "{:?}", typed.deferred);
}

#[test]
fn concrete_graft_impl_reports_missing_extra_and_mismatched_rites() {
    let (typed, _) = check(&[(
        "app",
        "graft Inspect {
             rite read(&self, n: int) -> int;
             rite reset(&mut self);
             rite closed(&self) -> bool;
         }
         tissue State { count: int, }
         impl Inspect for State {
             rite read(&mut self, n: int) -> int { return n; }
             rite closed(&self) -> int { return self.count; }
             rite extra(&self) {}
         }
         expose rite main() {}",
    )]);
    assert_eq!(typed.lesions.len(), 4, "{:?}", typed.lesions);
    assert!(typed
        .lesions
        .iter()
        .all(|lesion| lesion.code == "E211" && lesion.reckoning.len() == 1));
}

#[test]
fn duplicate_concrete_graft_impls_are_rejected() {
    let (typed, _) = check(&[(
        "app",
        "graft Marker {}
         tissue State { count: int, }
         impl Marker for State {}
         impl Marker for State {}
         expose rite main() {}",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E210");
    assert_eq!(typed.lesions[0].reckoning.len(), 1);
}

#[test]
fn concrete_graft_dispatch_reports_ambiguous_method_candidates() {
    let (typed, _) = check(&[(
        "app",
        "graft Left { rite read(&self) -> int; }
         graft Right { rite read(&self) -> int; }
         tissue State { count: int, }
         impl Left for State { rite read(&self) -> int { return self.count; } }
         impl Right for State { rite read(&self) -> int { return self.count; } }
         expose rite main(state: State) -> int { return state.read(); }",
    )]);
    assert_eq!(typed.lesions.len(), 1, "{:?}", typed.lesions);
    assert_eq!(typed.lesions[0].code, "E212");
    assert_eq!(typed.lesions[0].reckoning.len(), 2);
}

#[test]
fn expands_exported_style_shorthand_with_appearance_variants() {
    use necrosis_syntax::{Expr, SurfaceItem, TomeItem};

    let mut db = Database::default();
    let app = FileId(0);
    let theme = FileId(1);
    db.set_source(
        app,
        r#"graft theme; surface View { Text("Label") style type.body }"#,
    );
    db.set_source(
        theme,
        r"expose token type.body: text_style = { size: 16px, weight: 400 } {
        dark = { size: 18px, leading: 1.25 };
    }",
    );
    let resolved = db.resolve(&[Module::new(app, ["app"]), Module::new(theme, ["theme"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    let TomeItem::Surface(surface) = &resolved.tomes[0].1.tome.items[1].node else {
        panic!("expected surface");
    };
    let SurfaceItem::Element(element) = &surface.body.items[0].node else {
        panic!("expected widget");
    };
    let style = typed.element_style(element.span).expect("expanded style");
    assert_eq!(
        style.base.get("size"),
        Some(&Expr::Length(16.0, "px".into()))
    );
    assert_eq!(style.base.get("weight"), Some(&Expr::Int(400)));
    assert_eq!(
        style.appearances["dark"].get("size"),
        Some(&Expr::Length(18.0, "px".into()))
    );
    assert_eq!(
        style.appearances["dark"].get("leading"),
        Some(&Expr::Float(1.25))
    );
}

#[test]
fn records_direct_pulse_dependencies_by_binding_and_field() {
    use necrosis_infer::PulseProjection;
    use necrosis_syntax::{SurfaceItem, TomeItem};

    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        tissue Counter { count: pulse[int], }
        tissue Model { counter: Counter, }
        surface Stats(model: Model, extra: pulse[int]) {
            derived total: int = model.counter.count + model.counter.count + extra;
            Text(text: "{{literal}} {model.counter.count} {extra} {total}")
        }
        "#,
    );
    let resolved = db.resolve(&[Module::new(file, ["app"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    let TomeItem::Surface(surface) = &resolved.tomes[0].1.tome.items[2].node else {
        panic!("expected Stats surface");
    };
    let [derived, text] = surface.body.items.as_slice() else {
        panic!("expected a derived value and Text element");
    };
    assert!(matches!(derived.node, SurfaceItem::Derived(_)));
    assert!(matches!(text.node, SurfaceItem::Element(_)));
    for item in [derived, text] {
        let dependencies = typed.pulse_dependencies(item.span);
        assert_eq!(dependencies.len(), 2);
        assert_eq!(dependencies[0].declaration, surface.params[0].span);
        assert_eq!(
            dependencies[0].projections,
            [
                PulseProjection::Field("counter".into()),
                PulseProjection::Field("count".into())
            ],
        );
        assert_eq!(dependencies[1].declaration, surface.params[1].span);
        assert!(dependencies[1].projections.is_empty());
    }
}

#[test]
fn ambient_sources_keep_provider_sites_for_imported_children() {
    use necrosis_syntax::{SurfaceItem, TomeItem};

    let mut db = Database::default();
    let app = FileId(0);
    let components = FileId(1);
    db.set_source(
        app,
        "graft components::Label;
         surface Root {
             ambient ink: int = 0 {
                 ambient ink: color = #FFFFFF { Label() }
             }
             ambient ink: color = #111111 { Label() }
         }",
    );
    db.set_source(
        components,
        "expose surface Label { derived color_value: color = ambient(ink); }",
    );
    let resolved = db.resolve(&[
        Module::new(app, ["app"]),
        Module::new(components, ["components"]),
    ]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    let TomeItem::Surface(root) = &resolved.tomes[0].1.tome.items[1].node else {
        panic!("expected Root");
    };
    let [outer, second] = root.body.items.as_slice() else {
        panic!("expected two outer providers");
    };
    let SurfaceItem::Ambient(outer) = &outer.node else {
        panic!("expected an ambient provider");
    };
    let TomeItem::Expose(label) = &resolved.tomes[1].1.tome.items[0].node else {
        panic!("expected an exported surface");
    };
    let TomeItem::Surface(label) = &label.node else {
        panic!("expected Label");
    };
    let read = label.body.items[0].span;
    assert_eq!(
        typed.ambient_sources(read, "ink"),
        [outer.body.items[0].span, second.span],
    );
}

#[test]
fn records_reactive_surface_sites_without_observing_callback_bodies() {
    use necrosis_syntax::{SurfaceItem, TomeItem};

    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        surface Label(text: str) { Text(text) }
        surface View(count: pulse[int], flag: pulse[bool], ink: pulse[color], label: pulse[str]) {
            derived visible: bool = count > 0;
            derived enabled: bool = visible && flag;
            when enabled {
                Button(label, disabled: flag, on_press: rite() { count = count + 1; })
                Label(label)
                ambient shade: color = ink {
                    Text("{visible}") { color: ambient(shade) }
                }
            }
        }
        "#,
    );
    let resolved = db.resolve(&[Module::new(file, ["app"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    let TomeItem::Surface(surface) = &resolved.tomes[0].1.tome.items[1].node else {
        panic!("expected View");
    };
    let [visible, enabled, guard] = surface.body.items.as_slice() else {
        panic!("expected two derived values and a when region");
    };
    let SurfaceItem::When(region) = &guard.node else {
        panic!("expected when");
    };
    let [button, child, provider] = region.body.items.as_slice() else {
        panic!("expected a button, child surface, and provider");
    };
    let SurfaceItem::Ambient(ambient) = &provider.node else {
        panic!("expected ambient");
    };
    let text = &ambient.body.items[0];
    let SurfaceItem::Element(element) = &text.node else {
        panic!("expected Text");
    };
    let color = element.body.as_ref().unwrap().items[0].span;

    assert_eq!(typed.derived_dependencies(enabled.span), [visible.span]);
    assert_eq!(typed.derived_dependencies(guard.span), [enabled.span]);
    assert_eq!(typed.derived_dependencies(text.span), [visible.span]);
    assert_eq!(typed.ambient_dependencies(color), [provider.span]);
    for (site, parameters) in [
        (visible.span, vec![0]),
        (enabled.span, vec![1]),
        (button.span, vec![3, 1]),
        (child.span, vec![3]),
        (provider.span, vec![2]),
    ] {
        let declarations: Vec<_> = typed
            .pulse_dependencies(site)
            .iter()
            .map(|read| read.declaration)
            .collect();
        let expected: Vec<_> = parameters.iter().map(|&i| surface.params[i].span).collect();
        assert_eq!(declarations, expected);
    }
}

#[test]
fn records_pulse_fields_read_through_ambient_providers() {
    use necrosis_syntax::TomeItem;

    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        "tissue Theme { ink: pulse[color], }
         surface Label { Text(\"Label\") { color: ambient(theme).ink } }
         surface Root(theme: Theme) { ambient theme: Theme = theme { Label() } }",
    );
    let resolved = db.resolve(&[Module::new(file, ["app"])]);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    let TomeItem::Surface(label) = &resolved.tomes[0].1.tome.items[1].node else {
        panic!("expected Label");
    };
    let TomeItem::Surface(root) = &resolved.tomes[0].1.tome.items[2].node else {
        panic!("expected Root");
    };
    let necrosis_syntax::SurfaceItem::Element(text) = &label.body.items[0].node else {
        panic!("expected Text");
    };
    let color = text.body.as_ref().unwrap().items[0].span;
    let provider = root.body.items[0].span;
    assert_eq!(typed.ambient_dependencies(color), [provider]);
    assert_eq!(
        typed.pulse_dependencies(color),
        [necrosis_infer::PulseDependency {
            declaration: provider,
            projections: vec![necrosis_infer::PulseProjection::Field("ink".into())],
        }],
    );
}

#[test]
fn records_fixed_and_runtime_pulse_indexes_in_path_order() {
    use necrosis_infer::{PulseDependency, PulseProjection};
    use necrosis_syntax::TomeItem;

    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        "tissue Counter { value: pulse[int], }
         tissue Model { counters: [Counter; 2], }
         surface Panel(model: Model, selected: pulse[int]) {
             derived fixed: int = model.counters[0].value + model.counters[1].value;
             derived active: int = model.counters[selected].value + model.counters[selected].value;
             derived sliced: int = model.counters[0..2][0].value;
         }",
    );
    let resolved = db.resolve(&[Module::new(file, ["app"])]);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    let TomeItem::Surface(panel) = &resolved.tomes[0].1.tome.items[2].node else {
        panic!("expected Panel");
    };
    let counter = |index| PulseDependency {
        declaration: panel.params[0].span,
        projections: vec![
            PulseProjection::Field("counters".into()),
            index,
            PulseProjection::Field("value".into()),
        ],
    };
    assert_eq!(
        typed.pulse_dependencies(panel.body.items[0].span),
        [
            counter(PulseProjection::Index(0)),
            counter(PulseProjection::Index(1)),
        ],
    );
    assert_eq!(
        typed.pulse_dependencies(panel.body.items[1].span),
        [
            PulseDependency {
                declaration: panel.params[1].span,
                projections: vec![],
            },
            counter(PulseProjection::AnyIndex),
        ],
    );
    assert_eq!(
        typed.pulse_dependencies(panel.body.items[2].span),
        [PulseDependency {
            declaration: panel.params[0].span,
            projections: vec![
                PulseProjection::Field("counters".into()),
                PulseProjection::Slice,
                PulseProjection::Index(0),
                PulseProjection::Field("value".into()),
            ],
        }],
    );
}

#[test]
fn bit_operators_take_integers_only() {
    let src = "expose rite main() -> int { vessel a = 6; return a & 3 | a ^ 1 << 2 >> 1; }";
    let (typed, _) = check(&[("app", src)]);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    for (expr, found) in [
        ("1.0 & 2.0", "float"),
        ("true | false", "bool"),
        ("1.0 ^ 2.0", "float"),
        ("\"a\" << \"b\"", "str"),
        ("true >> false", "bool"),
    ] {
        let src = format!("expose rite main() {{ vessel x = {expr}; }}");
        let (typed, _) = check(&[("app", &src)]);
        let messages: Vec<_> = typed.lesions.iter().map(|lesion| &lesion.message).collect();
        assert_eq!(
            messages,
            [&format!(
                "arithmetic requires int or float, found `{found}`"
            )],
            "{expr}"
        );
    }
}
