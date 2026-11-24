use necrosis_borrow::{check, BorrowOutcome};
use necrosis_diags::FileId;
use necrosis_infer::infer;
use necrosis_resolve::{query::Database, Module};

fn analyze(src: &str) -> BorrowOutcome {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, src);
    let resolved = db.resolve(&[Module::new(file, ["app"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let inferred = infer(&resolved);
    assert!(inferred.lesions.is_empty(), "{:?}", inferred.lesions);
    check(&resolved, &inferred)
}

#[test]
fn moving_owned_values_reports_the_move_site() {
    let src = "rite take(value: ~str) {} rite main() {
        vessel name = ~\"hello\";
        take(name);
        take(name);
    }";
    let result = analyze(src);
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E301");
    assert_eq!(lesion.reckoning.len(), 1);
    let first = lesion.reckoning[0];
    assert!(first.start < lesion.span.start);
    assert_eq!(
        &src[first.start as usize..first.end as usize],
        "take(name);"
    );
    assert_eq!(
        &src[lesion.span.start as usize..lesion.span.end as usize],
        "take(name);"
    );
}

#[test]
fn copies_and_borrows_leave_the_original_available() {
    let result = analyze(
        "rite main() {
        vessel n = 42;
        vessel text = ~\"hello\";
        vessel _copy = n;
        vessel _borrow = &text;
        vessel _number = n;
        vessel _moved = text;
    }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty());
}

#[test]
fn reports_reads_before_initialization_and_unread_bindings() {
    let result = analyze(
        "rite main() {
        vessel mut value: int;
        vessel unused = 2;
        vessel _read = value;
        value = 4;
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(
        result
            .lesions
            .iter()
            .map(|lesion| lesion.code.as_str())
            .collect::<Vec<_>>(),
        ["E303", "E302"]
    );
}

#[test]
fn initialization_must_hold_in_both_branches() {
    let valid = analyze(
        "rite main(condition: bool) {
        vessel mut value: int;
        if condition { value = 1; } else { value = 2; }
        vessel _read = value;
    }",
    );
    assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);
    assert!(valid.deferred.is_empty());

    let invalid = analyze(
        "rite main(condition: bool) {
        vessel mut value: int;
        if condition { value = 1; }
        vessel _read = value;
    }",
    );
    assert_eq!(invalid.lesions.len(), 1, "{:?}", invalid.lesions);
    assert_eq!(invalid.lesions[0].code, "E302");
}

#[test]
fn terminating_paths_do_not_participate_in_the_join() {
    let result = analyze(
        "rite take(value: ~str) {} rite main(condition: bool) {
        vessel text = ~\"hello\";
        if condition { take(text); return; }
        take(text);
    }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty());
}

#[test]
fn a_move_on_one_branch_invalidates_the_join() {
    let result = analyze(
        "rite take(value: ~str) {} rite main(condition: bool) {
        vessel name = ~\"hello\";
        if condition { take(name); }
        take(name);
    }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
    assert!(result.deferred.is_empty());
}

#[test]
fn reinitialization_restores_availability() {
    let result = analyze(
        "rite take(value: ~str) {} rite main(condition: bool) {
        vessel mut name = ~\"hello\";
        if condition { take(name); }
        name = ~\"again\";
        take(name);
    }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty());
}

#[test]
fn a_shadowed_vessel_has_its_own_move_state() {
    let result = analyze(
        "rite take(value: ~str) {} rite main(condition: bool) {
        vessel name = ~\"outer\";
        if condition {
            vessel name = ~\"inner\";
            take(name);
        }
        take(name);
    }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty());
}

#[test]
fn unsupported_ownership_constructs_are_explicitly_deferred() {
    let result = analyze("rite main() { vessel _closure = rite() {}; }");
    assert!(result.lesions.is_empty());
    assert_eq!(result.deferred.len(), 1);
}

#[test]
fn detects_a_move_repeated_on_the_next_loop_iteration() {
    let result = analyze(
        "rite take(value: ~str) {} rite main(go: bool) {
        vessel text = ~\"hello\";
        while go { take(text); }
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
    assert_eq!(result.lesions[0].reckoning, [result.lesions[0].span]);
}

#[test]
fn reinitializing_before_the_back_edge_allows_the_next_iteration() {
    let result = analyze(
        "rite take(value: ~str) {} rite main(go: bool) {
        vessel mut text = ~\"hello\";
        while go { take(text); text = ~\"again\"; }
        take(text);
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn while_and_for_can_execute_zero_times() {
    let result = analyze(
        "rite main(go: bool) {
        vessel mut from_while: int;
        vessel mut from_for: int;
        while go { from_while = 1; }
        for item in 0..4 { from_for = item; }
        vessel _read_while = from_while;
        vessel _read_for = from_for;
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 2, "{:?}", result.lesions);
    assert!(result.lesions.iter().all(|lesion| lesion.code == "E302"));
}

#[test]
fn break_from_a_constant_loop_can_initialize_a_vessel() {
    let result = analyze(
        "rite main() {
        vessel mut value: int;
        while true { value = 1; break; }
        vessel _read = value;
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn continue_preserves_moves_and_targets_the_innermost_loop() {
    let result = analyze(
        "rite take(value: ~str) {} rite main(go: bool, skip: bool) {
        vessel mut value = ~\"hello\";
        while go {
            while true { break; }
            take(value);
            if skip { continue; }
            value = ~\"again\";
        }
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
}

#[test]
fn a_for_binding_is_initialized_on_every_iteration() {
    let result = analyze(
        "rite take(value: ~str) {} rite main() {
        for item in [~\"one\", ~\"two\"] { take(item); }
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn unreachable_loop_paths_do_not_defer_the_rest_of_the_function() {
    let result = analyze(
        "rite main() {
        while false { vessel _closure = rite() {}; }
        while true { if false { break; } }
        vessel _unreachable = rite() {};
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty());
}

#[test]
fn a_mutation_before_the_last_immutable_borrow_use_conflicts() {
    let result = analyze(
        "rite read(value: &int) {} rite main() {
        vessel mut number = 1;
        vessel view = &number;
        number = 2;
        read(view);
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E304");
    assert_eq!(result.lesions[0].reckoning.len(), 1);
}

#[test]
fn a_mutation_after_the_last_borrow_use_is_allowed() {
    let result = analyze(
        "rite read(value: &int) {} rite main() {
        vessel mut number = 1;
        vessel view = &number;
        read(view);
        number = 2;
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn an_alias_keeps_its_lender_borrowed_past_the_originals_last_use() {
    let result = analyze(
        "rite read(value: &int) {} rite main() {
        vessel mut number = 1;
        vessel view = &number;
        vessel alias = view;
        number = 2;
        read(alias);
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E304");
}

#[test]
fn an_immutable_borrow_prevents_moving_or_mutably_borrowing_its_lender() {
    let result = analyze(
        "rite read(value: &~str) {} rite take(value: ~str) {} rite main() {
        vessel mut text = ~\"hi\";
        vessel view = &text;
        vessel _exclusive = &mut text;
        take(text);
        read(view);
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 2, "{:?}", result.lesions);
    assert!(result.lesions.iter().all(|lesion| lesion.code == "E304"));
}

#[test]
fn a_returned_reference_cannot_borrow_a_local_vessel() {
    let result = analyze(
        "rite main() -> &int {
        vessel number = 1;
        vessel view = &number;
        return view;
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E306");
}

#[test]
fn an_outer_reference_cannot_outlive_a_nested_lender() {
    let result = analyze(
        "rite read(value: &int) {} rite main() {
        vessel mut view: &int;
        { vessel inner = 1; view = &inner; };
        read(view);
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E306");
}

#[test]
fn replacing_a_reference_ends_the_old_loan() {
    let result = analyze(
        "rite read(value: &int) {} rite main() {
        vessel mut first = 1;
        vessel second = 2;
        vessel mut view = &first;
        read(view);
        view = &second;
        first = 3;
        read(view);
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn borrows_follow_branch_joins_but_die_when_no_path_uses_them_again() {
    let result = analyze(
        "rite read(value: &int) {} rite main(go: bool) {
        vessel mut value = 1;
        vessel view = &value;
        if go { read(view); } else { read(view); }
        value = 2;
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn a_break_cannot_carry_a_borrow_of_a_loop_local_outside() {
    let result = analyze(
        "rite read(value: &int) {} rite main() {
        vessel mut view: &int;
        while true { vessel inner = 1; view = &inner; break; }
        read(view);
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E306");
}

#[test]
fn returning_an_input_reference_preserves_the_callers_lifetime() {
    let result = analyze(
        "rite main(input: &int) -> &int {
        vessel alias = input;
        return alias;
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn a_live_mutable_borrow_blocks_direct_reads_and_other_borrows() {
    let result = analyze(
        "rite main() {
        vessel mut number = 1;
        vessel unique = &mut number;
        vessel _read = number;
        vessel _shared = &number;
        vessel _competing = &mut number;
        vessel _through = *unique;
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 3, "{:?}", result.lesions);
    assert!(result.lesions.iter().all(|lesion| lesion.code == "E305"));
}

#[test]
fn a_mutable_borrow_releases_the_lender_after_its_last_use() {
    let result = analyze(
        "rite main() {
        vessel mut number = 1;
        vessel unique = &mut number;
        *unique = 2;
        vessel _read = *unique;
        number = 3;
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn moving_a_mutable_reference_keeps_the_loan_live() {
    let result = analyze(
        "rite main() {
        vessel mut number = 1;
        vessel unique = &mut number;
        vessel moved = unique;
        number = 2;
        vessel _read = *moved;
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E305");
}

#[test]
fn an_exclusive_reference_cannot_escape_its_lender() {
    let result = analyze(
        "rite main() -> &mut int {
        vessel mut number = 1;
        vessel unique = &mut number;
        return unique;
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E306");
}

#[test]
fn use_of_the_old_mutable_reference_after_transfer_is_a_move_error() {
    let result = analyze(
        "rite main() {
        vessel mut value = 1;
        vessel first = &mut value;
        vessel second = first;
        vessel _through = *second;
        vessel _invalid = *first;
    }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
}

#[test]
fn mutable_loans_can_follow_each_other_after_their_last_use() {
    let result = analyze(
        "rite main() {
        vessel mut value = 1;
        vessel first = &mut value;
        *first = 2;
        vessel second = &mut value;
        *second = 3;
        vessel _final = value;
    }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn moving_a_field_leaves_disjoint_fields_available() {
    let result = analyze(
        "tissue Data { payload: ~str, count: int, }
        rite take(value: ~str) {}
        rite main() {
            vessel data = Data { payload: ~\"hello\", count: 1 };
            take(data.payload);
            vessel _count = data.count;
            take(data.payload);
        }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
}

#[test]
fn a_partially_moved_record_cannot_be_used_whole() {
    let result = analyze(
        "tissue Data { payload: ~str, count: int, }
        rite take(value: ~str) {}
        rite read(value: Data) {}
        rite main() {
            vessel data = Data { payload: ~\"hello\", count: 1 };
            take(data.payload);
            read(data);
        }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
}

#[test]
fn replacing_a_moved_field_restores_the_whole_record() {
    let result = analyze(
        "tissue Data { payload: ~str, count: int, }
        rite take(value: ~str) {}
        rite read(value: Data) {}
        rite main() {
            vessel mut data = Data { payload: ~\"hello\", count: 1 };
            take(data.payload);
            data.payload = ~\"again\";
            read(data);
        }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn projected_loans_only_block_overlapping_fields() {
    let result = analyze(
        "tissue Data { left: int, right: int, }
        rite main() {
            vessel mut data = Data { left: 0, right: 0 };
            vessel view = &data.left;
            data.right = 1;
            data.left = 2;
            vessel _read = *view;
        }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E304");
}

#[test]
fn a_move_in_a_match_arm_reaches_the_join() {
    let result = analyze(
        "rite take(value: ~str) {}
        rite main(flag: bool) {
            vessel payload = ~\"hello\";
            match flag { true => take(payload), false => (), }
            take(payload);
        }",
    );
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
}

#[test]
fn option_pattern_bindings_are_initialized_and_lexically_scoped() {
    let result = analyze(
        "rite take(value: ~str) {}
        rite main(input: Option[~str]) {
            match input { Some(payload) => take(payload), None => (), }
        }",
    );
    assert!(result.deferred.is_empty());
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

macro_rules! negative_golden {
    ($test:ident, $code:literal, $source:literal, $highlight:literal) => {
        #[test]
        fn $test() {
            let result = analyze($source);
            assert!(result.deferred.is_empty(), "{:?}", result.deferred);
            assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
            let lesion = &result.lesions[0];
            assert_eq!(lesion.code, $code);
            let span = &($source)[lesion.span.start as usize..lesion.span.end as usize];
            assert_eq!(span, $highlight);
            if $code == "E303" {
                assert!(lesion.prognosis.is_some());
            } else {
                assert!(!lesion.reckoning.is_empty());
            }
        }
    };
}
negative_golden!(
    move_by_argument,
    "E301",
    "rite take(x: ~str) {} rite main() { vessel a = ~\"x\"; take(a); take(a); }",
    "take(a);"
);
negative_golden!(
    move_into_tuple,
    "E301",
    "rite main() { vessel a = ~\"x\"; vessel _pair = (a, 1); vessel _again = a; }",
    "vessel _again = a;"
);
negative_golden!(
    move_into_array,
    "E301",
    "rite main() { vessel a = ~\"x\"; vessel _items = [a]; vessel _again = a; }",
    "vessel _again = a;"
);
negative_golden!(
    move_into_option,
    "E301",
    "rite main() { vessel a = ~\"x\"; vessel _option = Some(a); vessel _again = a; }",
    "vessel _again = a;"
);
negative_golden!(move_into_record, "E301", "tissue Wrap { item: ~str, } rite main() { vessel a = ~\"x\"; vessel _box = Wrap { item: a }; vessel _again = a; }", "vessel _again = a;");
negative_golden!(move_of_owned_vector, "E301", "graft std::collections::Vec; rite main() { vessel a: ~Vec[int] = ~Vec::new(); vessel _save = a; vessel _again = a; }", "vessel _again = a;");
negative_golden!(
    borrow_after_move,
    "E301",
    "rite main() { vessel a = ~\"x\"; vessel _save = a; vessel _borrow = &a; }",
    "vessel _borrow = &a;"
);
negative_golden!(whole_use_after_field_move, "E301", "tissue Pair { a: ~str, b: int, } rite main() { vessel p = Pair { a: ~\"x\", b: 2 }; vessel _one = p.a; vessel _whole = p; }", "vessel _whole = p;");
negative_golden!(child_use_after_parent_move, "E301", "tissue Pair { a: ~str, b: int, } rite main() { vessel p = Pair { a: ~\"x\", b: 2 }; vessel _all = p; vessel _one = p.a; }", "vessel _one = p.a;");
negative_golden!(nested_partial_move, "E301", "tissue Item { x: ~str, } tissue Wrap { item: Item, } rite main() { vessel a = Wrap { item: Item { x: ~\"x\" } }; vessel _save = a.item.x; vessel _again = a.item; }", "vessel _again = a.item;");
negative_golden!(move_on_orelse_path, "E301", "rite take(x: ~str) -> bool { return true; } rite main(flag: bool) { vessel a = ~\"x\"; vessel _flag = flag || take(a); vessel _again = a; }", "vessel _again = a;");
negative_golden!(
    move_on_loop_break,
    "E301",
    "rite main() { vessel a = ~\"x\"; while true { vessel _save = a; break; } vessel _again = a; }",
    "vessel _again = a;"
);
negative_golden!(
    read_before_write,
    "E302",
    "rite main() { vessel mut n: int; vessel _read = n; n = 1; }",
    "vessel _read = n;"
);
negative_golden!(
    borrow_before_write,
    "E302",
    "rite main() { vessel n: int; vessel _read = &n; }",
    "vessel _read = &n;"
);
negative_golden!(
    call_before_write,
    "E302",
    "rite use(n: int) {} rite main() { vessel n: int; use(n); }",
    "use(n);"
);
negative_golden!(
    return_before_write,
    "E302",
    "rite main() -> int { vessel n: int; return n; }",
    "return n;"
);
negative_golden!(
    partial_if_initialization,
    "E302",
    "rite main(flag: bool) { vessel mut n: int; if flag { n = 1; } vessel _use = n; }",
    "vessel _use = n;"
);
negative_golden!(short_circuit_initialization, "E302", "rite main(flag: bool) { vessel mut n: bool; vessel _skip = flag && (n = true); vessel _use = n; }", "vessel _use = n;");
negative_golden!(
    use_in_first_loop_iteration,
    "E302",
    "rite main(flag: bool) { vessel mut n: int; while flag { vessel _use = n; n = 1; } }",
    "vessel _use = n;"
);
negative_golden!(
    project_from_uninitialized_record,
    "E302",
    "tissue Item { count: int, } rite main() { vessel item: Item; vessel _use = item.count; }",
    "vessel _use = item.count;"
);
negative_golden!(
    unread_initialized_name,
    "E303",
    "rite main() { vessel unused = true; }",
    "vessel unused = true;"
);
negative_golden!(
    unread_after_assignment,
    "E303",
    "rite main() { vessel mut unused: int; unused = 1; }",
    "vessel mut unused: int;"
);
negative_golden!(
    unread_shadowed_by_child,
    "E303",
    "rite main() { vessel outer = false; { vessel outer = 1; vessel _read = outer; }; }",
    "vessel outer = false;"
);
negative_golden!(
    unread_inside_a_branch,
    "E303",
    "rite main(flag: bool) { if flag { vessel unused = 1; } }",
    "vessel unused = 1;"
);
negative_golden!(
    unread_inside_a_loop,
    "E303",
    "rite main(flag: bool) { while flag { vessel unused = 1; } }",
    "vessel unused = 1;"
);
negative_golden!(
    write_borrowed_local,
    "E304",
    "rite main() { vessel mut n = 0; vessel r = &n; n = 1; vessel _read = *r; }",
    "n = 1;"
);
negative_golden!(move_borrowed_owner, "E304", "rite use(r: &~str) {} rite main() { vessel a = ~\"x\"; vessel r = &a; vessel _move = a; use(r); }", "vessel _move = a;");
negative_golden!(
    exclusive_borrow_of_shared_lender,
    "E304",
    "rite main() { vessel mut n = 0; vessel r = &n; vessel _unique = &mut n; vessel _read = *r; }",
    "vessel _unique = &mut n;"
);
negative_golden!(write_borrowed_field, "E304", "tissue Item { n: int, } rite main() { vessel mut a = Item { n: 0 }; vessel r = &a.n; a.n = 1; vessel _read = *r; }", "a.n = 1;");
negative_golden!(overwrite_parent_of_borrowed_field, "E304", "tissue Item { n: int, } rite main() { vessel mut a = Item { n: 0 }; vessel r = &a.n; a = Item { n: 1 }; vessel _read = *r; }", "a = Item { n: 1 };");
negative_golden!(borrowed_index_may_alias_another_index, "E304", "rite read(r: &int) {} rite main(i: int, j: int) { vessel mut a = [1, 2]; vessel r = &a[i]; a[j] = 8; read(r); }", "a[j] = 8;");
negative_golden!(copied_reference_keeps_shared_loan, "E304", "rite main() { vessel mut n = 0; vessel r = &n; vessel copy = r; n = 1; vessel _read = *copy; }", "n = 1;");
negative_golden!(loan_liveness_flows_through_loop, "E304", "rite main(flag: bool) { vessel mut n = 0; vessel r = &n; while flag { n = 1; vessel _read = *r; } }", "n = 1;");
negative_golden!(
    read_exclusive_lender,
    "E305",
    "rite main() { vessel mut n = 0; vessel r = &mut n; vessel _wrong = n; vessel _read = *r; }",
    "vessel _wrong = n;"
);
negative_golden!(
    write_exclusive_lender,
    "E305",
    "rite main() { vessel mut n = 0; vessel r = &mut n; n = 1; vessel _read = *r; }",
    "n = 1;"
);
negative_golden!(
    shared_borrow_of_exclusive_lender,
    "E305",
    "rite main() { vessel mut n = 0; vessel r = &mut n; vessel _wrong = &n; vessel _read = *r; }",
    "vessel _wrong = &n;"
);
negative_golden!(two_live_exclusive_loans, "E305", "rite main() { vessel mut n = 0; vessel r = &mut n; vessel _wrong = &mut n; vessel _read = *r; }", "vessel _wrong = &mut n;");
negative_golden!(write_lender_after_reference_transfer, "E305", "rite main() { vessel mut n = 0; vessel r = &mut n; vessel moved = r; n = 1; vessel _read = *moved; }", "n = 1;");
negative_golden!(read_exclusively_borrowed_field, "E305", "tissue Item { n: int, } rite main() { vessel mut a = Item { n: 0 }; vessel r = &mut a.n; vessel _wrong = a.n; vessel _read = *r; }", "vessel _wrong = a.n;");
negative_golden!(
    return_a_direct_local_borrow,
    "E306",
    "rite main() -> &int { vessel n = 0; return &n; }",
    "return &n;"
);
negative_golden!(
    return_a_named_local_borrow,
    "E306",
    "rite main() -> &int { vessel n = 0; vessel r = &n; return r; }",
    "return r;"
);
negative_golden!(
    return_an_exclusive_local_borrow,
    "E306",
    "rite main() -> &mut int { vessel mut n = 0; vessel r = &mut n; return r; }",
    "return r;"
);
negative_golden!(
    return_a_loan_of_a_field,
    "E306",
    "tissue Item { n: int, } rite main() -> &int { vessel a = Item { n: 0 }; return &a.n; }",
    "return &a.n;"
);
negative_golden!(
    borrow_escapes_a_nested_block,
    "E306",
    "rite main() { vessel mut r: &int; { vessel n = 0; r = &n; }; vessel _read = *r; }",
    "}"
);
negative_golden!(borrow_escapes_via_break, "E306", "rite main() { vessel mut r: &int; while true { vessel n = 0; r = &n; break; } vessel _read = *r; }", "break;");

#[test]
fn unconstrained_generic_parameters_have_move_semantics() {
    let result = analyze("rite repeat[T](value: T) -> T { vessel _first = value; return value; }");
    assert!(result.deferred.is_empty());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E301");
}

#[test]
fn a_reference_embedded_in_a_returned_variant_is_deferred() {
    let result = analyze(
        "rite main() -> Option[&int] {
        vessel n = 0;
        return Some(&n);
    }",
    );
    assert_eq!(result.deferred.len(), 1);
}

#[test]
fn user_defined_variant_reference_payloads_defer_region_analysis() {
    let result = analyze(
        "tissue Pocket { Ref(&int), }
        rite main() -> Pocket { vessel value = 1; return Pocket::Ref(&value); }",
    );
    assert_eq!(result.deferred.len(), 1);
    assert!(result.lesions.is_empty());
}
