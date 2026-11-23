//! End-to-end conformance for the core language in spec sections 3–5.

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
fn compound_tissues_and_slicing() {
    core(
        "tissue Point { x: float, y: float, }
         rite main() {
             vessel nums: [int; 5] = [1, 2, 3, 4, 5];
             vessel view: &[int] = &nums[1..4];
             vessel _pair: (int, str) = (view[0], \"answer\");
             vessel point = Point { x: 1.0, y: 3.0 };
             vessel _x = point.x;
             vessel _count: pulse[int] = pulse(0);
         }",
    );
}

#[test]
fn function_tissues_and_higher_order_calls() {
    core(
        "tissue BinaryOp = fn(int, int) -> int;
         rite add(left: int, right: int) -> int { return left + right; }
         rite apply(op: BinaryOp, left: int, right: int) -> int { return op(left, right); }
         rite main() -> int { return apply(add, 20, 22); }",
    );
}

#[test]
fn reference_tissues_respect_last_use() {
    core(
        "rite change(target: &mut str) { *target = \"new\"; }
         rite main() {
             vessel mut owned = ~\"hello\";
             vessel borrowed: &str = &owned;
             vessel _value = *borrowed;
             vessel edit: &mut str = &mut owned;
             change(edit);
             vessel latest: &str = &owned;
             vessel _read = *latest;
         }",
    );
}

#[test]
fn functions_vessels_fossils_and_control_flow() {
    core(
        "fossil LIMIT: int = 3;
         rite id[T](value: T) -> T { return value; }
         rite main(enabled: bool) -> int {
             vessel mut total: int;
             if enabled { total = 0; } else { total = 1; }
             for step in 0..=LIMIT { total = total + step; }
             while total < 20 { total = total + 1; }
             match enabled { true => return id(total), false => return 0, }
         }",
    );
}

#[test]
fn ownership_transfer_and_stack_copies() {
    core(
        "rite consume(payload: ~str) { io::println(payload); }
         rite use(number: int) {}
         rite main() {
             vessel message: ~str = ~\"hello\";
             consume(message);
             vessel number = 1;
             use(number);
             use(number);
         }",
    );
}
