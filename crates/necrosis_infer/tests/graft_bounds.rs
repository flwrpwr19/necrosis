use necrosis_diags::FileId;
use necrosis_infer::{infer, Inferred};
use necrosis_resolve::{query::Database, Module};

fn check(source: &str) -> Inferred {
    let mut db = Database::default();
    db.set_source(FileId(0), source);
    let resolved = db.resolve(&[Module::new(FileId(0), ["app"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    infer(&resolved)
}

#[test]
fn bounded_rite_dispatches_and_accepts_implementer() {
    let result = check(
        "graft Drawable { rite bounds(&self) -> int; }
         tissue Point { x: int, }
         impl Drawable for Point { rite bounds(&self) -> int { return self.x; } }
         rite render[T: Drawable](point: &T) -> int { return point.bounds(); }
         rite main(point: &Point) -> int { return render(point); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn bounded_rite_rejects_missing_graft_at_call() {
    let result = check(
        "graft Drawable { rite bounds(&self) -> int; }
         tissue Point { x: int, }
         rite render[T: Drawable](point: &T) -> int { return point.bounds(); }
         rite main(point: &Point) -> int { return render(point); }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E213");
    assert_eq!(result.lesions[0].reckoning.len(), 1);
}

#[test]
fn bound_is_forwarded_between_rites() {
    let result = check(
        "graft Drawable { rite bounds(&self) -> int; }
         rite render[T: Drawable](point: &T) -> int { return point.bounds(); }
         rite forward[U: Drawable](point: &U) -> int { return render(point); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn associated_tissues_specialize_graft_rites() {
    let result = check(
        "graft Iterator { tissue Item; rite next(&mut self) -> Option[Item]; }
         tissue Cursor { value: int, }
         impl Iterator for Cursor {
             tissue Item = int;
             rite next(&mut self) -> Option[Item] { return Some(self.value); }
         }
         rite main(cursor: &mut Cursor) -> Option[int] { return cursor.next(); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn generic_graft_arguments_and_blanket_nominal_impls_specialize_rites() {
    let result = check(
        "graft Convert[Out] { rite convert(self) -> Out; }
         tissue Wrapper[T] { value: T, }
         impl[T] Convert[T] for Wrapper[T] {
             rite convert(self) -> T { return self.value; }
         }
         rite main(value: Wrapper[int]) -> int { return value.convert(); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn builtin_ord_bound_allows_comparison_and_rejects_unordered_inputs() {
    let ordering = "rite max[T: Ord](left: T, right: T) -> T {
        if left > right { return left; } return right;
    }";
    let valid = check(&format!(
        "{ordering} rite main() -> int {{ return max(1, 2); }}"
    ));
    assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);
    assert!(valid.deferred.is_empty(), "{:?}", valid.deferred);
    let invalid = check(&format!(
        "{ordering} rite main() -> bool {{ return max(true, false); }}"
    ));
    assert_eq!(invalid.lesions.len(), 1, "{:?}", invalid.lesions);
    assert_eq!(invalid.lesions[0].code, "E213");
}

#[test]
fn generic_graft_bound_checks_implementation_arguments() {
    let declarations = "graft Convert[Out] { rite convert(self) -> Out; }
         tissue Wrapper[T] { value: T, }
         impl[T] Convert[T] for Wrapper[T] {
             rite convert(self) -> T { return self.value; }
         }
         rite get[T: Convert[int]](value: T) -> int { return value.convert(); }";
    let valid = check(&format!(
        "{declarations} rite main(input: Wrapper[int]) -> int {{ return get(input); }}"
    ));
    assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);
    assert!(valid.deferred.is_empty(), "{:?}", valid.deferred);
    let invalid = check(&format!(
        "{declarations} rite main(input: Wrapper[bool]) -> int {{ return get(input); }}"
    ));
    assert_eq!(invalid.lesions.len(), 1, "{:?}", invalid.lesions);
    assert_eq!(invalid.lesions[0].code, "E213");
}

#[test]
fn blanket_impl_is_available_for_unbounded_tissues() {
    let result = check(
        "graft Identity { rite identity(self) -> Self; }
         impl[T] Identity for T { rite identity(self) -> Self { return self; } }
         rite check_bound[T: Identity](value: T) -> T { return value.identity(); }
         rite main() -> int { return check_bound(1).identity(); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn conditional_blanket_impl_checks_its_own_bound() {
    let declarations = "graft IsGreater { rite greater(self, other: Self) -> bool; }
         impl[T: Ord] IsGreater for T {
             rite greater(self, other: Self) -> bool { return self > other; }
         }
         rite compare[T: IsGreater](first: T, second: T) -> bool {
             return first.greater(second);
         }";
    let valid = check(&format!(
        "{declarations} rite main() -> bool {{ return compare(2, 1); }}"
    ));
    assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);
    assert!(valid.deferred.is_empty(), "{:?}", valid.deferred);
    let invalid = check(&format!(
        "{declarations} rite main() -> bool {{ return compare(false, true); }}"
    ));
    assert_eq!(invalid.lesions.len(), 1, "{:?}", invalid.lesions);
    assert_eq!(invalid.lesions[0].code, "E213");
}

#[test]
fn inherent_rite_bounds_are_checked_at_call() {
    let declarations = "tissue Host { value: int, }
         impl Host {
             rite max[T: Ord](&self, a: T, b: T) -> T {
                 if a > b { return a; } return b;
             }
         }";
    let valid = check(&format!(
        "{declarations} rite main(host: &Host) -> int {{ return host.max(3, 1); }}"
    ));
    assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);
    assert!(valid.deferred.is_empty(), "{:?}", valid.deferred);
    let invalid = check(&format!(
        "{declarations} rite main(host: &Host) -> bool {{ return host.max(true, false); }}"
    ));
    assert_eq!(invalid.lesions.len(), 1, "{:?}", invalid.lesions);
    assert_eq!(invalid.lesions[0].code, "E213");
}

#[test]
fn specialized_inherent_impl_dispatches_only_for_its_receiver() {
    let result = check(
        "tissue Wrapper[T] { value: T, }
         impl Wrapper[int] { rite get(&self) -> int { return self.value; } }
         impl Wrapper[bool] { rite get(&self) -> bool { return self.value; } }
         rite main(a: &Wrapper[int], b: &Wrapper[bool]) -> (int, bool) {
             return (a.get(), b.get());
         }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn specification_graft_example_checks() {
    let specification = include_str!("../../../necrosis-spec-v0.3.md");
    let (_, section) = specification
        .split_once("## 6. Graft (Traits / Interfaces)")
        .unwrap();
    let (_, example) = section.split_once("```necrosis\n").unwrap();
    let (example, _) = example.split_once("```").unwrap();
    let result = check(example);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn missing_associated_tissue_is_reported() {
    let result = check(
        "graft Output { tissue Item; rite get(&self) -> Item; }
         tissue Record { value: int, }
         impl Output for Record { rite get(&self) -> int { return self.value; } }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E211");
    assert!(result.lesions[0]
        .message
        .contains("missing associated tissue"));
    assert_eq!(result.lesions[0].reckoning.len(), 1);
}

#[test]
fn an_importing_tome_can_implement_a_graft_for_an_imported_tissue() {
    let mut db = Database::default();
    db.set_source(FileId(0), "graft model::Point; graft model::Read; impl Read for Point { rite read(&self) -> int { return self.x; } } rite main(point: Point) -> int { return point.read(); }");
    db.set_source(
        FileId(1),
        "expose tissue Point { x: int, } expose graft Read { rite read(&self) -> int; }",
    );
    let resolved = db.resolve(&[
        Module::new(FileId(0), ["app"]),
        Module::new(FileId(1), ["model"]),
    ]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let result = infer(&resolved);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn matching_graft_impls_in_two_tomes_are_coherent_locally() {
    let mut db = Database::default();
    db.set_source(FileId(0), "graft model::Point; graft model::Read; impl Read for Point { rite read(&self) -> int { return self.x; } } rite app(point: Point) -> int { return point.read(); }");
    db.set_source(FileId(1), "expose tissue Point { x: int, } expose graft Read { rite read(&self) -> int; } impl Read for Point { rite read(&self) -> int { return self.x + 1; } } rite lib(point: Point) -> int { return point.read(); }");
    let resolved = db.resolve(&[
        Module::new(FileId(0), ["app"]),
        Module::new(FileId(1), ["model"]),
    ]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    let result = infer(&resolved);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn a_bounded_rite_can_return_an_associated_tissue_from_its_receiver() {
    let result = check(
        "graft Iterator { tissue Item; rite next(&mut self) -> Option[Item]; }
         tissue Cursor { value: int, }
         impl Iterator for Cursor {
             tissue Item = int;
             rite next(&mut self) -> Option[Item] { return Some(self.value); }
         }
         rite next[T: Iterator](cursor: &mut T) -> Option[T::Item] { return cursor.next(); }
         rite main(cursor: &mut Cursor) -> Option[int] { return next(cursor); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn a_concrete_call_checks_the_associated_tissue_against_its_context() {
    let result = check(
        "graft Read { tissue Value; rite read(&self) -> Value; }
         tissue Data { value: int, }
         impl Read for Data {
             tissue Value = int;
             rite read(&self) -> Value { return self.value; }
         }
         rite get[T: Read](data: &T) -> T::Value { return data.read(); }
         rite main(data: &Data) -> bool { return get(data); }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E201");
}

#[test]
fn graft_type_parameters_can_have_their_own_bounds() {
    let result = check(
        "graft Encode[T: Ord] { rite encode(&self, item: T) -> T; }
         tissue Encoder { count: int, }
         impl Encode[int] for Encoder { rite encode(&self, item: int) -> int { return self.count + item; } }
         rite main(encoder: Encoder) -> int { return encoder.encode(2); }",
    );
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(result.deferred.is_empty(), "{:?}", result.deferred);
}

#[test]
fn graft_impl_checks_the_bounds_on_its_graft_arguments() {
    let result = check(
        "graft Encode[T: Ord] { rite encode(&self, item: T) -> T; }
         tissue Encoder { count: int, }
         impl Encode[bool] for Encoder { rite encode(&self, item: bool) -> bool { return item; } }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E213");
}

#[test]
fn blanket_impl_conflicts_with_an_earlier_overlapping_nominal_impl() {
    let result = check(
        "graft Identity { rite identity(self) -> Self; }
         tissue Box { value: int, }
         impl Identity for Box { rite identity(self) -> Self { return self; } }
         impl[T] Identity for T { rite identity(self) -> Self { return self; } }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E210");
}

#[test]
fn earlier_blanket_impl_conflicts_with_a_later_overlapping_nominal_impl() {
    let result = check(
        "graft Identity { rite identity(self) -> Self; }
         tissue Box { value: int, }
         impl[T] Identity for T { rite identity(self) -> Self { return self; } }
         impl Identity for Box { rite identity(self) -> Self { return self; } }",
    );
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E210");
}

#[test]
fn receivers_that_leave_out_their_arguments_conflict() {
    for (first, second) in [
        ("Option", "Option"),
        ("Option", "Option[int]"),
        ("Result", "Result"),
        ("Option[Option]", "Option[Option[str]]"),
    ] {
        let typed = check(&format!(
            "graft A {{ rite a(self); }} impl A for {first} {{ rite a(self) {{}} }} impl A for {second} {{ rite a(self) {{}} }} expose rite main() {{}}"
        ));
        let codes: Vec<_> = typed
            .lesions
            .iter()
            .map(|lesion| lesion.code.as_str())
            .collect();
        assert_eq!(codes, ["E210"], "{first} and {second}: {:?}", typed.lesions);
    }
    let typed = check("graft A { rite a(self); } impl A for Option { rite a(self) {} } impl A for Result { rite a(self) {} } expose rite main() {}");
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
}
