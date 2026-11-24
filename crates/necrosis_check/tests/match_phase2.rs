//! Phase 2 match conformance through the semantic pipeline.

use necrosis_check::{check, Report};
use necrosis_diags::{FileId, Severity};
use necrosis_resolve::{query::Database, Module};

fn report(source: &str) -> Report {
    let file = FileId(0);
    let mut database = Database::default();
    database.set_source(file, source);
    check(&mut database, &[Module::new(file, ["patterns"])])
}

#[test]
fn reports_nested_boolean_witness() {
    let result = report(
        "rite case(value: Option[bool]) -> int {
            return match value { None => 0, Some(true) => 1, };
        }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E401");
    assert!(result.lesions[0].message.contains("Some(false)"));
}

#[test]
fn reports_missing_result_payload_tissue() {
    let result = report(
        "rite case(value: Result[int, str]) -> int {
            return match value { Ok(_) => 0, };
        }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E401");
    assert!(result.lesions[0].message.contains("Err(str)"));
}

#[test]
fn reports_collectively_redundant_arm() {
    let result = report(
        "rite case(value: (bool, bool)) -> int {
            return match value {
                (true, _) => 1,
                (false, _) => 0,
                (_, true) => 2,
            };
        }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "W402");
    assert_eq!(result.lesions[0].severity, Severity::Warning);
}

#[test]
fn record_patterns_follow_declaration_order_and_bind_fields() {
    let result = report(
        "tissue Point[T] { y: T, visible: bool, }
        rite case(value: Point[int]) -> int {
            return match value {
                Point { visible: true, y: n } => n,
                Point { y: _, visible: false } => 0,
            };
        }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred_types.is_empty());
    assert!(result.deferred_ownership.is_empty());
}

macro_rules! exhaustive {
    ($name:ident, $source:expr) => {
        #[test]
        fn $name() {
            let result = report($source);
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
    };
}

macro_rules! missing {
    ($name:ident, $source:expr, $witness:expr) => {
        #[test]
        fn $name() {
            let result = report($source);
            assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
            assert_eq!(result.lesions[0].code, "E401");
            assert_eq!(
                result.lesions[0].message,
                concat!("match not exhaustive: missing `", $witness, "`")
            );
            assert!(
                result.deferred_types.is_empty(),
                "{:?}",
                result.deferred_types
            );
        }
    };
}

macro_rules! rejected {
    ($name:ident, $source:expr, $code:expr, $message:expr) => {
        #[test]
        fn $name() {
            let result = report($source);
            assert!(
                result
                    .lesions
                    .iter()
                    .any(|lesion| lesion.code == $code && lesion.message.contains($message)),
                "{:?}",
                result.lesions
            );
        }
    };
}

exhaustive!(
    standalone_boolean,
    "rite choose(a: bool) -> int { return match a { true => 0, false => 1, }; }"
);
exhaustive!(overlapping_tuple_rectangles, "rite choose(a: (bool, bool)) -> int { return match a { (true, _) => 0, (_, true) => 1, (false, false) => 2, }; }");
exhaustive!(tuple_exact_corners, "rite choose(a: (bool, bool)) -> int { return match a { (false, false) => 0, (false, true) => 1, (true, false) => 2, (true, true) => 3, }; }");
exhaustive!(nested_tuple, "rite choose(a: ((bool, bool), bool)) -> int { return match a { ((true, _), _) => 0, ((false, true), _) => 1, ((false, false), true) => 2, ((false, false), false) => 3, }; }");
exhaustive!(
    singleton_tuple,
    "rite choose(a: (bool,)) -> int { return match a { (true,) => 0, (false,) => 1, }; }"
);
exhaustive!(
    unit_tuple_pattern,
    "rite choose() -> int { return match () { () => 0, }; }"
);
exhaustive!(result_partitions_both_payloads, "rite choose(a: Result[bool, bool]) -> int { return match a { Ok(true) => 0, Ok(false) => 1, Err(false) => 2, Err(true) => 3, }; }");
exhaustive!(nested_options, "rite choose(a: Option[Option[bool]]) -> int { return match a { Some(Some(true)) => 0, Some(Some(false)) => 1, Some(None) => 2, None => 3, }; }");
exhaustive!(qualified_builtin_variants, "rite choose(a: Option[bool]) -> int { return match a { Option::Some(true) => 0, Some(false) => 1, Option::None => 2, }; }");
exhaustive!(recursive_user_constructor, "tissue Chain { Link(bool, Chain), End, } rite choose(a: Chain) -> int { return match a { Chain::Link(true, _) => 0, Chain::Link(false, _) => 1, Chain::End => 2, }; }");
exhaustive!(generic_user_constructor, "tissue Boxed[T] { Item(T), Empty, } rite choose(a: Boxed[(bool, bool)]) -> int { return match a { Boxed::Item((true, _)) => 0, Boxed::Item((false, _)) => 1, Boxed::Empty => 2, }; }");
exhaustive!(partial_record_fields, "tissue Pair { flag: bool, number: int, } rite choose(a: Pair) -> int { return match a { Pair { flag: true } => 0, Pair { flag: false } => 1, }; }");
exhaustive!(record_pun, "tissue Boxed { number: int, } rite choose(a: Boxed) -> int { return match a { Boxed { number } => number, }; }");
exhaustive!(nested_record_patterns, "tissue Inner { flag: bool, } tissue Outer { inner: Inner, } rite choose(a: Outer) -> int { return match a { Outer { inner: Inner { flag: true } } => 0, Outer { inner: Inner { flag: false } } => 1, }; }");
exhaustive!(
    wildcard_open_domain,
    "rite choose(a: int) -> int { return match a { -1 => 0, 1 => 1, _ => 2, }; }"
);
exhaustive!(
    binding_open_domain,
    "rite choose(a: int) -> int { return match a { -1 => 0, n => n, }; }"
);
exhaustive!(
    diverging_arm_joins_live_value,
    "rite choose(a: bool) -> int { return match a { true => return 0, false => 1, }; }"
);
exhaustive!(
    all_arms_diverge,
    "rite choose(a: bool) -> int { match a { true => return 0, false => return 1, } }"
);
exhaustive!(
    statement_discards_different_arm_types,
    r#"rite choose(a: bool) { match a { true => 0, false => "ok", } }"#
);

missing!(
    boolean_witness_true,
    "rite choose(a: bool) -> int { return match a { false => 0, }; }",
    "true"
);
missing!(
    tuple_witness_missing_corner,
    "rite choose(a: (bool, bool)) -> int { return match a { (true, _) => 0, (_, true) => 1, }; }",
    "(false, false)"
);
missing!(
    singleton_witness_tracks_comma,
    "rite choose(a: (bool,)) -> int { return match a { (false,) => 0, }; }",
    "(true,)"
);
missing!(missing_unit_constructor, "tissue Status { Ready, Pending, } rite choose(a: Status) -> int { return match a { Status::Ready => 0, }; }", "Status::Pending");
missing!(generic_variant_witness, "tissue Status[T] { Ready(T), Pending, } rite choose(a: Status[bool]) -> int { return match a { Status::Ready(false) => 0, Status::Pending => 1, }; }", "Status::Ready(true)");
missing!(nested_record_witness, "tissue Pair { flag: bool, number: int, } rite choose(a: Pair) -> int { return match a { Pair { flag: true } => 0, }; }", "Pair { flag: false, number: _ }");
missing!(
    integer_concrete_witness,
    "rite choose(a: int) -> int { return match a { -1 => 0, 0 => 1, 1 => 2, }; }",
    "2"
);
missing!(
    string_concrete_witness,
    "rite choose(a: str) -> int { return match a { \"\" => 0, \"0\" => 1, }; }",
    "\"1\""
);
missing!(
    char_concrete_witness,
    "rite choose(a: char) -> int { return match a { 'a' => 0, }; }",
    "'b'"
);
missing!(
    float_concrete_witness,
    "rite choose(a: float) -> int { return match a { -0.0 => 0, 1.0 => 1, }; }",
    "2.0"
);

rejected!(duplicate_fields, "tissue Pair { flag: bool, } rite choose(a: Pair) -> int { return match a { Pair { flag: true, flag: false } => 0, }; }", "E201", "duplicate pattern field `flag`");
rejected!(unknown_field, "tissue Pair { flag: bool, } rite choose(a: Pair) -> int { return match a { Pair { other: true } => 0, }; }", "E206", "unknown pattern field `other`");
rejected!(
    duplicate_binding,
    "rite choose(a: (int, int)) -> int { return match a { (n, n) => n, }; }",
    "E201",
    "duplicate pattern binding `n`"
);
rejected!(wrong_record_tissue, "tissue A { flag: bool, } tissue B { flag: bool, } rite choose(a: A) -> int { return match a { B { flag: n } => 0, }; }", "E201", "mismatched tissue");
rejected!(wrong_record_field_pattern, "tissue Pair { flag: bool, } rite choose(a: Pair) -> int { return match a { Pair { flag: 1 } => 0, }; }", "E201", "mismatched tissue");
rejected!(
    wrong_nested_constructor_arity,
    "rite choose(a: Option[bool]) -> int { return match a { Some(true, false) => 0, _ => 1, }; }",
    "E201",
    "expects one payload pattern"
);
rejected!(
    inconsistent_live_result_tissues,
    "rite choose(a: bool) -> int { return match a { true => 0, false => \"text\", }; }",
    "E201",
    "mismatched tissue"
);
rejected!(
    repeated_float_zero_is_redundant,
    "rite choose(a: float) -> int { return match a { 0.0 => 0, -0.0 => 1, _ => 2, }; }",
    "W402",
    "unreachable"
);
rejected!(wildcard_covers_record, "tissue Pair { flag: bool, } rite choose(a: Pair) -> int { return match a { _ => 0, Pair { flag: true } => 1, }; }", "W402", "unreachable");

exhaustive!(
    impossible_constructor_payload_is_not_missing,
    "rite choose(a: Option[never]) -> int { return match a { None => 0, }; }"
);
missing!(
    impossible_constructor_does_not_hide_missing_live_payload,
    "tissue Item { Impossible(never), Live(bool), }
     rite choose(a: Item) -> int { return match a { Item::Live(false) => 0, }; }",
    "Item::Live(true)"
);

#[test]
fn unreachable_arm_does_not_hide_a_missing_case() {
    let result = report(
        "rite choose(a: bool) -> int {
            return match a { true => 1, true => 2, };
        }",
    );
    assert_eq!(result.lesions.len(), 2, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E401");
    assert_eq!(result.lesions[1].code, "W402");
}

#[test]
fn unreachable_arm_does_not_join_return_or_ownership_paths() {
    let result = report(
        "rite consume(a: ~str) {}
         rite choose(a: bool, payload: ~str) -> int {
             match a { _ => 1, true => consume(payload), }
             consume(payload);
             return 0;
         }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "W402");
    assert!(result.deferred_ownership.is_empty());
}

exhaustive!(
    record_shorthand_binds_even_with_a_variant_name,
    "tissue Config { None: int, }
     rite choose(a: Config) -> int {
         return match a { Config { None } => None, };
     }"
);
