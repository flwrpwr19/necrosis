use necrosis_borrow::{check, BorrowOutcome};
use necrosis_diags::FileId;
use necrosis_infer::infer;
use necrosis_resolve::{query::Database, Module};

fn analyze(source: &str) -> BorrowOutcome {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(file, source);
    let resolved = database.resolve(&[Module::new(file, ["app"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let inferred = infer(&resolved);
    assert!(inferred.lesions.is_empty(), "{:?}", inferred.lesions);
    check(&resolved, &inferred)
}

fn conflict(source: &str, code: &str, operation: &str, origin: &str) {
    let result = analyze(source);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, code);
    assert_eq!(
        &source[lesion.span.start as usize..lesion.span.end as usize],
        operation
    );
    assert_eq!(lesion.reckoning.len(), 1);
    let first = lesion.reckoning[0];
    assert_eq!(&source[first.start as usize..first.end as usize], origin);
}

#[test]
fn two_inline_exclusive_arguments_conflict() {
    conflict(
        "rite take(a: &mut int, b: &mut int) {}
         rite main() { vessel mut n = 0; take(&mut n, &mut n); }",
        "E305",
        "take(&mut n, &mut n);",
        "take(&mut n, &mut n);",
    );
}

#[test]
fn shared_first_inline_argument_keeps_the_lender_borrowed() {
    conflict(
        "rite take(a: &int, b: &mut int) {}
         rite main() { vessel mut n = 0; take(&n, &mut n); }",
        "E304",
        "take(&n, &mut n);",
        "take(&n, &mut n);",
    );
}

#[test]
fn named_argument_application_extends_the_previous_loan_through_the_call() {
    conflict(
        "rite take(a: &int, b: &mut int) {}
         rite main() { vessel mut n = 0; vessel r = &n; take(r, &mut n); }",
        "E304",
        "take(r, &mut n);",
        "vessel r = &n;",
    );
}

#[test]
fn independent_exclusive_call_loans_end_after_the_call() {
    let result = analyze(
        "rite take(a: &mut int, b: &mut int) {}
         rite main() {
             vessel mut left = 0;
             vessel mut right = 1;
             take(&mut left, &mut right);
             left = right;
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

const COUNTER: &str = "tissue Counter { value: int, }
    impl Counter {
        rite read(&self) -> int { return self.value; }
        rite set(&mut self, value: int) { self.value = value; }
        rite use_ref(&mut self, other: &int) { self.value = *other; }
        rite take(self) -> int { return self.value; }
    }";

#[test]
fn mutable_method_receiver_allows_shared_reads_in_arguments() {
    for argument in ["counter.value", "counter.read()"] {
        let result = analyze(&format!(
            "{COUNTER} rite main() {{
            vessel mut counter = Counter {{ value: 1 }};
            counter.set({argument});
        }}"
        ));
        assert!(
            result.lesions.is_empty(),
            "{argument}: {:?}",
            result.lesions
        );
        assert!(
            result.deferred.is_empty(),
            "{argument}: {:?}",
            result.deferred
        );
    }
}

#[test]
fn mutable_receiver_activation_rejects_shared_argument_loan() {
    let source = format!(
        "{COUNTER} rite main() {{
        vessel mut counter = Counter {{ value: 1 }};
        counter.use_ref(&counter.value);
    }}"
    );
    conflict(
        &source,
        "E304",
        "counter.use_ref(&counter.value);",
        "counter.use_ref(&counter.value);",
    );
}

#[test]
fn moving_method_receiver_consumes_it() {
    let source = format!(
        "{COUNTER} rite main() {{
        vessel counter = Counter {{ value: 1 }};
        counter.take();
        counter.read();
    }}"
    );
    conflict(&source, "E301", "counter.read();", "counter.take();");
}

#[test]
fn method_body_cannot_return_reference_to_local() {
    conflict(
        "tissue Counter { value: int, }
         impl Counter {
             rite invalid(&self) -> &int {
                 vessel n = self.value;
                 return &n;
             }
         }",
        "E306",
        "return &n;",
        "vessel n = self.value;",
    );
}

#[test]
fn shared_method_through_exclusive_reference_keeps_base_loan_live() {
    conflict(
        "tissue Counter { value: int, }
         impl Counter { rite inspect(&self, value: int) {} }
         rite main() {
             vessel mut counter = Counter { value: 1 };
             vessel r = &mut counter;
             r.inspect(counter.value);
         }",
        "E305",
        "r.inspect(counter.value);",
        "vessel r = &mut counter;",
    );
}

#[test]
fn shared_reborrow_keeps_the_original_exclusive_loan_live() {
    conflict(
        "rite main() { vessel mut n = 0; vessel r = &mut n; vessel s = &*r;
          n = 1; vessel _read = *s; }",
        "E305",
        "n = 1;",
        "vessel r = &mut n;",
    );
}

#[test]
fn reborrow_of_input_can_be_returned() {
    let result = analyze("rite main(r: &mut int) -> &int { return &*r; }");
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn reborrow_of_local_cannot_be_returned() {
    conflict(
        "rite main() -> &int { vessel mut n = 0; vessel r = &mut n; return &*r; }",
        "E306",
        "return &*r;",
        "vessel r = &mut n;",
    );
}

#[test]
fn a_returned_block_cannot_carry_a_reference_to_local_storage() {
    conflict(
        "rite main() -> &int { return { vessel n = 0; &n }; }",
        "E306",
        "&n",
        "vessel n = 0;",
    );
}

macro_rules! loan_case {
    ($name:ident, $source:expr, $code:literal, $operation:literal, $origin:literal) => {
        #[test]
        fn $name() {
            conflict($source, $code, $operation, $origin);
        }
    };
}

loan_case!(
    exclusive_argument_conflicts_with_direct_read,
    "rite take(a: &mut int, b: int) {}
     rite main() { vessel mut n = 0; take(&mut n, n); }",
    "E305",
    "take(&mut n, n);",
    "take(&mut n, n);"
);
loan_case!(
    exclusive_first_argument_conflicts_with_shared_second_argument,
    "rite take(a: &mut int, b: &int) {}
     rite main() { vessel mut n = 0; take(&mut n, &n); }",
    "E305",
    "take(&mut n, &n);",
    "take(&mut n, &n);"
);
loan_case!(
    whole_record_shared_argument_conflicts_with_exclusive_field_argument,
    "tissue Point { x: int, }
     rite take(a: &Point, b: &mut int) {}
     rite main() { vessel mut p = Point { x: 0 }; take(&p, &mut p.x); }",
    "E304",
    "take(&p, &mut p.x);",
    "take(&p, &mut p.x);"
);
loan_case!(
    exclusive_field_argument_conflicts_with_shared_parent_argument,
    "tissue Point { x: int, }
     rite take(a: &mut int, b: &Point) {}
     rite main() { vessel mut p = Point { x: 0 }; take(&mut p.x, &p); }",
    "E305",
    "take(&mut p.x, &p);",
    "take(&mut p.x, &p);"
);
loan_case!(
    exclusive_dynamic_index_arguments_can_alias,
    "rite take(a: &mut int, b: &mut int) {}
     rite main(i: int, j: int) { vessel mut a = [1, 2]; take(&mut a[i], &mut a[j]); }",
    "E305",
    "take(&mut a[i], &mut a[j]);",
    "take(&mut a[i], &mut a[j]);"
);
loan_case!(
    shared_reference_argument_blocks_write_inside_another_argument,
    "rite take(a: &int, b: int) {}
     rite main() { vessel mut n = 0; take(&n, { n = 1; n }); }",
    "E304",
    "n = 1;",
    "take(&n, { n = 1; n });"
);
loan_case!(
    moved_reference_argument_holds_its_exclusive_loan,
    "rite take(a: &mut int, value: int) {}
     rite main() { vessel mut n = 0; vessel r = &mut n; take(r, n); }",
    "E305",
    "take(r, n);",
    "vessel r = &mut n;"
);
loan_case!(
    receiver_reservation_blocks_argument_write,
    &format!(
        "{COUNTER} rite main() {{
        vessel mut counter = Counter {{ value: 1 }};
        counter.set({{ counter.value = 2; 1 }});
    }}"
    ),
    "E304",
    "counter.value = 2;",
    "counter.set({ counter.value = 2; 1 });"
);
loan_case!(
    nested_mutable_method_cannot_activate_over_outer_reservation,
    "tissue Counter { value: int, }
     impl Counter {
         rite set(&mut self, value: int) { self.value = value; }
         rite change(&mut self) -> int { self.value = 1; return self.value; }
     }
     rite main() {
         vessel mut counter = Counter { value: 1 };
         counter.set(counter.change());
     }",
    "E304",
    "counter.set(counter.change());",
    "counter.set(counter.change());"
);
loan_case!(
    shared_method_receiver_conflicts_with_mutable_inline_argument,
    "tissue Counter { value: int, }
     impl Counter { rite inspect(&self, value: &mut int) {} }
     rite main() {
         vessel mut counter = Counter { value: 1 };
         counter.inspect(&mut counter.value);
     }",
    "E304",
    "counter.inspect(&mut counter.value);",
    "counter.inspect(&mut counter.value);"
);
loan_case!(
    receiver_activation_conflicts_with_shared_loan_used_after_call,
    &format!(
        "{COUNTER} rite main() {{
        vessel mut counter = Counter {{ value: 1 }};
        vessel r = &counter.value;
        counter.set(2);
        vessel _read = *r;
    }}"
    ),
    "E304",
    "counter.set(2);",
    "vessel r = &counter.value;"
);
loan_case!(
    mutable_method_reservation_conflicts_with_live_exclusive_loan,
    &format!(
        "{COUNTER} rite main() {{
        vessel mut counter = Counter {{ value: 1 }};
        vessel r = &mut counter.value;
        counter.set(2);
        vessel _read = *r;
    }}"
    ),
    "E305",
    "counter.set(2);",
    "vessel r = &mut counter.value;"
);
loan_case!(
    shared_reborrow_blocks_writing_through_parent_reference,
    "rite main(r: &mut int) { vessel child = &*r; *r = 2; vessel _read = *child; }",
    "E304",
    "*r = 2;",
    "vessel child = &*r;"
);
loan_case!(
    copied_reborrow_holds_the_original_lender,
    "rite main() {
        vessel mut n = 0; vessel r = &mut n; vessel child = &*r;
        vessel copy = child; n = 3; vessel _read = *copy;
     }",
    "E305",
    "n = 3;",
    "vessel r = &mut n;"
);
loan_case!(
    returned_named_reborrow_checks_original_lender,
    "rite main() -> &int {
        vessel mut n = 0; vessel r = &mut n; vessel child = &*r; return child;
     }",
    "E306",
    "return child;",
    "vessel r = &mut n;"
);
loan_case!(
    returned_match_arm_cannot_borrow_local,
    "rite main(flag: bool, r: &int) -> &int {
         vessel n = 0; return match flag { true => &n, false => r, };
     }",
    "E306",
    "true => &n,",
    "vessel n = 0;"
);
loan_case!(
    returned_if_branch_cannot_borrow_local,
    "rite main(flag: bool, r: &int) -> &int {
         vessel n = 0; return if flag { &n } else { r };
     }",
    "E306",
    "&n",
    "vessel n = 0;"
);

loan_case!(
    explicit_return_region_rejects_different_input_region,
    "rite main(left: &'a int, right: &'b int) -> &'a int { return right; }",
    "E306",
    "return right;",
    "right: &'b int"
);
loan_case!(
    input_region_is_preserved_across_alias_and_reborrow,
    "rite main(left: &'a int, right: &'b mut int) -> &'a int {
         vessel alias = right;
         vessel child = &*alias;
         return child;
     }",
    "E306",
    "return child;",
    "right: &'b mut int"
);

#[test]
fn returning_either_reference_with_the_declared_region_is_valid() {
    let result = analyze(
        "rite main(flag: bool, left: &'a int, right: &'a int) -> &'a int {
             return if flag { left } else { right };
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

loan_case!(
    collection_element_loan_remains_live_through_option_binding,
    "graft std::collections::Vec; rite main() {
         vessel mut values = Vec::new();
         values.push(42);
         vessel first = values.get(0);
         values.push(17);
         match first { Some(item) => { vessel _read = *item; }, None => {}, }
     }",
    "E304",
    "values.push(17);",
    "vessel first = values.get(0);"
);
loan_case!(
    collection_element_pattern_binding_holds_its_lender,
    "graft std::collections::Vec; rite main() {
         vessel mut values = Vec::new();
         values.push(42);
         match values.get(0) {
             Some(item) => { values.push(17); vessel _read = *item; },
             None => {},
         }
     }",
    "E304", "values.push(17);", "match values.get(0) {\n             Some(item) => { values.push(17); vessel _read = *item; },\n             None => {},\n         }"
);

#[test]
fn the_loan_ends_after_the_collections_last_borrowed_element_use() {
    let result = analyze(
        "graft std::collections::Vec; rite main() {
             vessel mut values = Vec::new();
             values.push(42);
             vessel first = values.get(0);
             match first { Some(item) => { vessel _read = *item; }, None => {}, }
             values.push(17);
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn named_return_region_extends_only_the_matching_argument() {
    conflict(
        "rite first(a: &'a int, b: &'b int) -> &'a int { return a; }
         rite main() -> int {
             vessel mut x = 1; vessel mut y = 2;
             vessel r = first(&x, &y);
             y = 5;
             x = 6;
             return *r + y;
         }",
        "E304",
        "x = 6;",
        "vessel r = first(&x, &y);",
    );
}

#[test]
fn alternative_named_return_arguments_keep_both_origins_live() {
    conflict(
        "rite choose(which: bool, a: &'a int, b: &'a int) -> &'a int {
             if which { return a; } return b;
         }
         rite main() -> int {
             vessel mut x = 1; vessel mut y = 2;
             vessel r = choose(false, &x, &y);
             y = 7;
             return *r;
         }",
        "E304",
        "y = 7;",
        "vessel r = choose(false, &x, &y);",
    );
}

#[test]
fn reference_returning_call_cannot_escape_a_local_lender() {
    conflict(
        "rite pass(a: &'a int) -> &'a int { return a; }
         rite main(input: &'a int) -> &'a int {
             vessel local = 1; return pass(&local);
         }",
        "E306",
        "return pass(&local);",
        "return pass(&local);",
    );
}

#[test]
fn reference_returning_call_can_forward_an_input_region() {
    let result = analyze(
        "rite pass(a: &'a int) -> &'a int { return a; }
         rite main(input: &'a int) -> &'a int { return pass(input); }",
    );
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn call_results_keep_the_argument_reference_before_later_argument_writes() {
    conflict(
        "rite first(a: &'a int, _b: int) -> &'a int { return a; }
         rite main() -> int {
             vessel mut x = 1; vessel y = 2; vessel mut r = &x;
             vessel result = first(r, { r = &y; 0 });
             x = 3;
             return *result + x;
         }",
        "E304",
        "x = 3;",
        "vessel mut r = &x;",
    );
}

macro_rules! unsupported_origin {
    ($name:ident, $source:literal) => {
        #[test]
        fn $name() {
            let result = analyze($source);
            assert!(
                !result.deferred.is_empty(),
                "analysis reported full ownership coverage without tracking the origin"
            );
        }
    };
}

unsupported_origin!(reference_argument_from_match_is_disclosed_as_deferred,
    "rite take(a: &int, b: &mut int) {}
     rite main(flag: bool) { vessel mut n = 0; take(match flag { true => &n, false => &n, }, &mut n); }");
unsupported_origin!(
    reference_from_a_generic_identity_is_disclosed_as_deferred,
    "rite id[T](input: T) -> T { return input; }
     rite take(a: &int, b: &mut int) {}
     rite main() { vessel mut n = 0; take(id(&n), &mut n); }"
);
#[test]
fn unannotated_field_does_not_supply_an_explicit_return_region() {
    conflict(
        "tissue Holder { value: &int, }
         rite main(holder: Holder) -> &'a int { return holder.value; }",
        "E306",
        "return holder.value;",
        "holder: Holder",
    );
}
unsupported_origin!(
    reference_written_to_a_field_is_disclosed_as_deferred,
    "tissue Holder { value: &int, }
     rite main(h: &mut Holder) { vessel n = 0; h.value = &n; }"
);
unsupported_origin!(
    reference_pushed_into_a_vector_is_disclosed_as_deferred,
    "graft std::collections::Vec;
     rite main(values: &mut Vec[&int]) { vessel n = 0; values.push(&n); }"
);
unsupported_origin!(match_reference_in_record_result_is_disclosed_as_deferred,
    "tissue Holder { value: &int, }
     rite main(flag: bool) -> Holder { vessel n = 0; return Holder { value: match flag { true => &n, false => &n, } }; }");

#[test]
fn borrowed_iteration_cannot_return_an_item_from_a_local_collection() {
    let result = analyze(
        "rite escape(incoming: &int) -> &int {
             vessel local = [1];
             for item in &local { return item; }
             return incoming;
         }",
    );
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E306");
    assert_eq!(result.lesions[0].reckoning.len(), 1);
}

#[test]
fn borrowed_iteration_holds_the_collection_through_the_loop_body() {
    let result = analyze(
        "rite main() {
             vessel mut values = [1];
             for item in &values { values[0] = *item; break; }
         }",
    );
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E304");
    assert_eq!(result.lesions[0].reckoning.len(), 1);
}

#[test]
fn borrowed_iteration_can_return_an_item_with_the_input_region() {
    let result = analyze(
        "rite first(values: &'a [int], fallback: &'a int) -> &'a int {
             for item in values { return item; }
             return fallback;
         }",
    );
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}
