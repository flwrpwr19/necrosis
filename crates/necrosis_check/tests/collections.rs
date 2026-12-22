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
fn vector_program_checks_from_construction_through_iteration() {
    let result = report(
        "graft std::collections::Vec;
         graft std::io;
         rite main() {
             vessel mut nums: Vec[int] = Vec::new();
             nums.push(1);
             nums.push(2);
             nums.push(3);
             for n in &nums { io::println(n); }
             vessel first: Option = nums.get(0);
             io::println(first);
             vessel last: Option = nums.pop();
             io::println(last);
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
}

#[test]
fn map_program_checks_construction_and_lookup() {
    let result = report(
        "graft std::collections::Map;
         graft std::io;
         rite main() {
             vessel mut scores: Map[str, int] = Map::new();
             scores.insert(\"alice\", 100);
             scores.insert(\"bob\", 85);
             match scores.get(\"alice\") {
                 Some(score) => io::println(score),
                 None => io::println(\"not found\"),
             }
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
}

#[test]
fn vector_and_map_methods_enforce_mutability_and_type_arguments() {
    let result = report(
        "graft std::collections;
         rite main(vec: collections::Vec[int], map: &mut collections::Map[str, int]) {
             vec.push(1);
             vec.get(false);
             map.get(0);
             map.insert(\"alice\", false);
             map.insert(\"alice\");
         }",
    );
    assert_eq!(result.lesions.len(), 5, "{:?}", result.lesions);
    assert!(result.lesions.iter().all(|lesion| lesion.code == "E201"));
}

#[test]
fn distinct_map_instances_infer_key_and_value_types_independently() {
    let result = report(
        "graft std::collections::Map;
         rite main() -> int {
             vessel mut first = Map::new();
             vessel mut second = Map::new();
             first.insert(\"a\", 10);
             second.insert(0, true);
             return match first.get(\"a\") {
                 Some(number) => *number,
                 None => 0,
             };
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
}

macro_rules! collection_case {
    ($name:ident, $source:literal, $expected:expr) => {
        #[test]
        fn $name() {
            let result = report(concat!(
                "graft std::collections::Vec; graft std::collections::Map;",
                $source
            ));
            let codes: Vec<_> = result
                .lesions
                .iter()
                .map(|lesion| lesion.code.as_str())
                .collect();
            assert_eq!(codes, $expected, "{:?}", result.lesions);
            if codes.is_empty() {
                assert!(
                    result.deferred_types.is_empty(),
                    "{:?}",
                    result.deferred_types
                );
            }
        }
    };
}

collection_case!(
    vector_push_accepts_a_mutable_reference,
    "rite add(values: &mut Vec[int]) { values.push(1); }",
    [] as [&str; 0]
);
collection_case!(
    vector_push_rejects_a_shared_reference,
    "rite add(values: &Vec[int]) { values.push(1); }",
    ["E201"]
);
collection_case!(
    mutable_binding_does_not_make_shared_vector_reference_writable,
    "rite add(values: &Vec[int]) { vessel mut x = values; x.push(1); }",
    ["E201"]
);
collection_case!(
    vector_pop_returns_an_owned_payload,
    "rite add(values: &mut Vec[int]) -> Option[int] { return values.pop(); }",
    [] as [&str; 0]
);
collection_case!(
    vector_pop_keeps_the_receiver_item_type,
    "rite add(values: &mut Vec[int]) -> Option[bool] { return values.pop(); }",
    ["E201"]
);
collection_case!(
    vector_get_returns_a_shared_payload,
    "rite lookup(values: &Vec[int]) -> Option[&int] { return values.get(0); }",
    [] as [&str; 0]
);
collection_case!(
    vector_get_cannot_return_a_mutable_payload,
    "rite lookup(values: &Vec[int]) -> Option[&mut int] { return values.get(0); }",
    ["E201"]
);
collection_case!(
    vector_get_rejects_a_range,
    "rite lookup(values: &Vec[int]) { values.get(0..2); }",
    ["E201"]
);
collection_case!(
    map_constructor_rejects_value_arguments,
    "rite main() { Map::new(1); }",
    ["E201"]
);
collection_case!(
    map_get_borrows_its_declared_value_type,
    "rite lookup(values: &Map[bool, str]) -> Option[&str] { return values.get(true); }",
    [] as [&str; 0]
);
collection_case!(
    map_get_rejects_a_key_from_a_different_tissue,
    "rite lookup(values: &Map[bool, str]) { values.get(1); }",
    ["E201"]
);
collection_case!(
    map_insert_can_mutate_through_an_exclusive_reference,
    "rite update(values: &mut Map[int, bool]) { values.insert(0, true); }",
    [] as [&str; 0]
);
collection_case!(
    map_insert_rejects_mutating_a_shared_reference,
    "rite update(values: &Map[int, bool]) { values.insert(0, true); }",
    ["E201"]
);
collection_case!(map_nested_values_are_inferred_from_insert,
    "rite main() -> Map[int, Vec[bool]] { vessel mut map = Map::new(); vessel mut numbers = Vec::new(); numbers.push(true); map.insert(1, numbers); return map; }",
    [] as [&str; 0]);
collection_case!(len_is_shared_for_vectors_maps_and_strings,
    "rite size(a: &Vec[int], b: &Map[int, bool], c: &str) -> int { return a.len() + b.len() + c.len(); }",
    [] as [&str; 0]);
collection_case!(
    emptiness_works_on_read_only_collections,
    "rite empty(a: &Vec[int], b: &Map[int, bool]) -> bool { return a.is_empty() && b.is_empty(); }",
    [] as [&str; 0]
);
collection_case!(
    an_index_store_needs_a_mutable_vector,
    "rite main() { vessel items: Vec[int] = Vec::new(); items[0] = 1; }",
    ["E201"]
);
collection_case!(
    an_index_store_rejects_a_shared_reference,
    "rite set(items: &Vec[int]) { items[0] = 1; }",
    ["E201"]
);
collection_case!(
    an_index_store_checks_the_element_tissue,
    r#"rite set(items: &mut Vec[int]) { items[0] = "one"; }"#,
    ["E201"]
);
collection_case!(
    one_vector_cannot_be_borrowed_mutably_twice_in_a_call,
    "rite both(a: &mut Vec[int], b: &mut Vec[int]) { a.push(1); b.push(1); }
     rite main() { vessel mut items: Vec[int] = Vec::new(); both(&mut items, &mut items); }",
    ["E305"]
);
collection_case!(
    a_vector_cannot_be_read_while_a_call_borrows_it_mutably,
    "rite add(items: &mut Vec[int], n: int) { items.push(n); }
     rite main() { vessel mut items: Vec[int] = Vec::new(); add(&mut items, items[0]); }",
    ["E305"]
);
collection_case!(
    a_tuple_vessel_moves_its_source,
    "rite main() {
         vessel items: Vec[int] = Vec::new();
         vessel pair = (items, 1);
         vessel (_first, _second) = pair;
         vessel (_third, _fourth) = pair;
     }",
    ["E301"]
);
collection_case!(
    a_tuple_vessel_reports_each_unread_name,
    "rite main() { vessel (left, _right) = (1, 2); }",
    ["E303"]
);
collection_case!(
    a_tuple_vessel_is_immutable_by_default,
    "rite main() -> int { vessel (left, _right) = (1, 2); left = 3; return left; }",
    ["E201"]
);

#[test]
fn a_tuple_vessel_reports_a_shape_that_does_not_fit() {
    for (value, message) in [
        ("(1, 2, 3)", "cannot unpack `(int, int, int)` into 2 parts"),
        ("3", "cannot unpack `int` into 2 parts"),
    ] {
        let result = report(&format!(
            "rite main() -> int {{ vessel (left, right) = {value}; return left + right; }}"
        ));
        assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
        assert_eq!(result.lesions[0].message, message);
    }
}
