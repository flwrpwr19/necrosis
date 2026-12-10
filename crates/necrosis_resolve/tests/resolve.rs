use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module, Resolved, Target};

fn resolve(sources: &[(&str, &str)]) -> std::sync::Arc<Resolved> {
    let mut db = Database::default();
    let modules: Vec<_> = sources
        .iter()
        .enumerate()
        .map(|(index, (path, source))| {
            let file = FileId(u32::try_from(index).unwrap());
            db.set_source(file, source);
            Module::new(file, path.split("::"))
        })
        .collect();
    db.resolve(&modules)
}

#[test]
fn imported_and_reexported_names_share_a_symbol() {
    let result = resolve(&[
        (
            "main",
            "graft bridge as b; graft math::add as plus; rite main() { b::sum(); plus(); }",
        ),
        ("bridge", "expose graft math::add as sum;"),
        ("math", "expose rite add() {}"),
    ]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    let add = result.exports(FileId(2))["add"];
    assert_eq!(result.exports(FileId(1))["sum"], add);
    assert!(matches!(add, Target::Symbol(_)));
    assert_eq!(
        result
            .references
            .iter()
            .filter(|reference| reference.target == add)
            .count(),
        2
    );
}

#[test]
fn private_members_are_inaccessible() {
    let result = resolve(&[
        ("main", "graft math; rite main() { math::hidden(); }"),
        ("math", "rite hidden() {}"),
    ]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E104");
    assert_eq!(result.lesions[0].reckoning[0].file, FileId(1));
}

#[test]
fn cycles_report_import_sites_and_diamonds_are_valid() {
    let cycle = resolve(&[("a", "graft b;"), ("b", "graft c;"), ("c", "graft a;")]);
    assert_eq!(cycle.lesions.len(), 1, "{:?}", cycle.lesions);
    assert_eq!(cycle.lesions[0].code, "E102");
    assert_eq!(cycle.lesions[0].reckoning.len(), 2);
    let diamond = resolve(&[
        ("root", "graft left; graft right;"),
        ("left", "graft common;"),
        ("right", "graft common;"),
        ("common", "expose rite run() {}"),
    ]);
    assert!(diamond.lesions.is_empty(), "{:?}", diamond.lesions);
}

#[test]
fn shadowing_resolves_initializer_before_new_binding() {
    let result = resolve(&[("main", "rite f(x: int) { vessel x = x; return x; }")]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    let targets: Vec<_> = result
        .references
        .iter()
        .filter(|reference| reference.path == ["x"])
        .map(|reference| reference.target)
        .collect();
    assert_eq!(targets.len(), 2);
    assert_ne!(targets[0], targets[1]);
}

#[test]
fn distinguishes_unknown_from_use_before_declaration() {
    let result = resolve(&[("main", "rite f() { later; unknown; vessel later = 1; }")]);
    assert_eq!(
        result
            .lesions
            .iter()
            .map(|lesion| lesion.code.as_str())
            .collect::<Vec<_>>(),
        ["E103", "E101"]
    );
    assert_eq!(result.lesions[0].reckoning.len(), 1);
}

macro_rules! lexical_pair {
    ($test:ident, $valid:literal, $invalid:literal, $code:literal) => {
        #[test]
        fn $test() {
            let valid = resolve(&[("main", $valid)]);
            assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);
            let invalid = resolve(&[("main", $invalid)]);
            let codes: Vec<_> = invalid
                .lesions
                .iter()
                .map(|lesion| lesion.code.as_str())
                .collect();
            assert_eq!(codes, [$code], "{:?}", invalid.lesions);
        }
    };
}

lexical_pair!(
    parameter,
    "rite f(x: int) { x; }",
    "rite f(x: int) { y; }",
    "E101"
);
lexical_pair!(
    branch_scope,
    "rite f() { if true { vessel x = 1; x; } }",
    "rite f() { if true { vessel x = 1; } x; }",
    "E101"
);
lexical_pair!(
    loop_scope,
    "rite f() { for x in [1] { x; } }",
    "rite f() { for x in [1] {} x; }",
    "E101"
);
lexical_pair!(
    loop_iterable,
    "rite f(x: int) { for x in [x] {} }",
    "rite f() { for x in [x] {} }",
    "E101"
);
lexical_pair!(
    match_binding,
    "rite f(x: Option) { match x { Some(y) => y, } }",
    "rite f(x: Option) { match x { Some(y) => z, } }",
    "E101"
);
lexical_pair!(
    separate_arms,
    "rite f(x: Option) { match x { Some(y) => y, None => 0, } }",
    "rite f(x: Option) { match x { Some(y) => y, None => y, } }",
    "E101"
);
lexical_pair!(
    variant_lookup,
    "rite f(x: Option) { match x { Some(y) => y, } }",
    "rite f(x: Option) { match x { Missing(y) => y, } }",
    "E101"
);
lexical_pair!(
    closure_capture,
    "rite f(x: int) { vessel make = rite() { x }; }",
    "rite f() { vessel make = rite() { x }; }",
    "E101"
);
lexical_pair!(
    closure_parameter,
    "rite f() { vessel make = rite(x: int) { x }; }",
    "rite f() { vessel make = rite(x: int) { x }; x; }",
    "E101"
);
lexical_pair!(
    function_recursion,
    "rite f() { f(); }",
    "rite f() { g(); }",
    "E101"
);
lexical_pair!(
    forward_rite,
    "rite f() { g(); } rite g() {}",
    "rite f() { g(); } rite h() {}",
    "E101"
);
lexical_pair!(
    generic_annotation,
    "rite f[T](item: T) {}",
    "rite f[T](item: U) {}",
    "E101"
);
lexical_pair!(
    generic_bound,
    "rite f[T: Ord](item: T) {}",
    "rite f[T: Missing](item: T) {}",
    "E101"
);
lexical_pair!(
    field_annotation,
    "tissue A { item: int, }",
    "tissue A { item: Unknown, }",
    "E101"
);
lexical_pair!(
    function_annotation,
    "rite f(callback: fn(int) -> int) {}",
    "rite f(callback: fn(int) -> Unknown) {}",
    "E101"
);
lexical_pair!(
    array_size,
    "fossil N: int = 2; vessel a: [int; N];",
    "vessel a: [int; N]; fossil N: int = 2;",
    "E103"
);
lexical_pair!(
    record_constructor,
    "tissue T { x: int, } rite f() { T { x: 2 }; }",
    "tissue T { x: int, } rite f() { U { x: 2 }; }",
    "E101"
);
lexical_pair!(
    initializer_self_reference,
    "rite f() { vessel x = 1; vessel x = x; }",
    "rite f() { vessel x = x; }",
    "E103"
);
lexical_pair!(
    nested_pending,
    "rite f() { vessel x = 1; if true { x; vessel x = 2; } }",
    "rite f() { if true { x; } vessel x = 2; }",
    "E103"
);
lexical_pair!(
    top_level_initialization,
    "vessel x = 1; vessel y = x;",
    "vessel y = x; vessel x = 1;",
    "E103"
);
lexical_pair!(
    unique_declarations,
    "rite a() {} rite b() {}",
    "rite a() {} rite a() {}",
    "E105"
);
lexical_pair!(
    std_member,
    "graft std::io as output; rite f() { output::println(1); }",
    "graft std::io as output; rite f() { output::unknown(1); }",
    "E101"
);
lexical_pair!(std_tome, "graft std::io;", "graft std::unknown;", "E101");
lexical_pair!(
    surface_state,
    "surface A(x: int) { Text(x) }",
    "surface A(x: int) { Text(y) }",
    "E101"
);
lexical_pair!(
    surface_derived,
    "surface A { derived x: int = 1; Text(x) }",
    "surface A { derived x: int = z; Text(x) }",
    "E101"
);
lexical_pair!(
    surface_component,
    "surface A {} surface B { A() }",
    "surface A {} surface B { Missing() }",
    "E101"
);

#[test]
fn nested_tome_and_private_reexport() {
    let valid = resolve(&[
        ("main", "graft utils::math::add; rite f() { add(); }"),
        ("utils::math", "expose rite add() {}"),
    ]);
    assert!(valid.lesions.is_empty(), "{:?}", valid.lesions);

    let invalid = resolve(&[
        ("main", "graft bridge; rite f() { bridge::add(); }"),
        ("bridge", "graft utils::math::add;"),
        ("utils::math", "expose rite add() {}"),
    ]);
    assert_eq!(invalid.lesions.len(), 1);
    assert_eq!(invalid.lesions[0].code, "E104");
}

#[test]
fn resolves_phase_zero_corpus() {
    for (name, src) in [
        (
            "hello",
            include_str!("../../necrosis_syntax/tests/cases/positive/hello.nc"),
        ),
        (
            "greet",
            include_str!("../../necrosis_syntax/tests/cases/positive/greet.nc"),
        ),
        (
            "counter",
            include_str!("../../necrosis_syntax/tests/cases/positive/counter.nc"),
        ),
        (
            "fib",
            include_str!("../../necrosis_syntax/tests/cases/positive/fib.nc"),
        ),
        (
            "filter",
            include_str!("../../necrosis_syntax/tests/cases/positive/filter.nc"),
        ),
        (
            "result",
            include_str!("../../necrosis_syntax/tests/cases/positive/result.nc"),
        ),
    ] {
        let mut database = Database::default();
        let source = FileId(0);
        let theme = FileId(1);
        database.set_source(source, src);
        database.set_source(theme, include_str!("../../necrosis_driver/stdlib/theme.nc"));
        let result = database.resolve(&[
            Module::new(source, [name]),
            Module::bundled_std(theme, "theme"),
        ]);
        assert!(result.lesions.is_empty(), "{name}: {:?}", result.lesions);
    }
}

#[test]
fn query_reuses_result_until_source_or_module_path_changes() {
    use std::sync::Arc;
    let mut db = Database::default();
    let file = FileId(0);
    let main = [Module::new(file, ["main"])];
    db.set_source(file, "rite f() {}");
    let old = db.resolve(&main);
    assert!(Arc::ptr_eq(&old, &db.resolve(&main)));
    db.set_source(file, "rite f() { missing; }");
    let new = db.resolve(&main);
    assert!(!Arc::ptr_eq(&old, &new));
    assert!(old.lesions.is_empty());
    assert_eq!(new.lesions[0].code, "E101");
    assert!(!Arc::ptr_eq(
        &new,
        &db.resolve(&[Module::new(file, ["renamed"])])
    ));
    assert!(db.remove_source(file));
    assert!(db.resolve(&main).tomes.is_empty());
}

lexical_pair!(
    nested_block_capture,
    "rite f() { vessel x = 3; while true { x; break; } }",
    "rite f() { while true { vessel x = 3; break; } x; }",
    "E101"
);
lexical_pair!(
    graft_method_annotation,
    "graft Iterable { tissue Item; rite next(&self) -> Item; }",
    "graft Iterable { tissue Other; rite next(&self) -> Item; }",
    "E101"
);
lexical_pair!(
    implementation_target,
    "tissue Counter { value: int, } impl Counter { rite read(&self) { self.value; } }",
    "tissue Counter { value: int, } impl Other { rite read(&self) { self.value; } }",
    "E101"
);
lexical_pair!(
    duplicate_import_alias,
    "graft std::io as a; graft std::fmt as b;",
    "graft std::io as a; graft std::fmt as a;",
    "E105"
);

lexical_pair!(
    exported_initializer_order,
    "expose vessel x = 1;",
    "expose vessel x = x;",
    "E103"
);

#[test]
fn surface_component_shadows_bootstrap_widget() {
    let result = resolve(&[("main", "expose surface Text {} surface A { Text() }")]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert_eq!(
        result.references[0].target,
        result.exports(FileId(0))["Text"]
    );
}

lexical_pair!(
    layout_dimensions_are_scoped,
    "surface View { when width < 600px && height < 400px {} } rite f(width: int) -> int { return width; }",
    "surface View { when width < 600px {} } rite f() -> int { return width; }",
    "E101"
);
lexical_pair!(
    ambient_lookup_is_scoped,
    "surface View(mode: int) { Text(ambient(mode)) }",
    "surface View {} rite f(mode: int) { ambient(mode); }",
    "E101"
);

#[test]
fn application_logic_and_surface_resolve_in_the_same_tome() {
    let result = resolve(&[(
        "app",
        "tissue Record { count: int, }
         rite increment(count: int) -> int { return count + 1; }
         surface Counter(model: Record) {
             Text(increment(model.count))
         }",
    )]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    let call = result
        .references
        .iter()
        .find(|reference| reference.path == ["increment"])
        .unwrap();
    let Target::Symbol(symbol) = call.target else {
        panic!("expected an application declaration")
    };
    assert_eq!(result.definitions[symbol.0].name, "increment");
}

#[test]
fn private_enum_variants_cannot_be_imported() {
    let result = resolve(&[
        ("app", "graft model::State::Ready;"),
        ("model", "tissue State { Ready, }"),
    ]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E104");
}

#[test]
fn duplicate_variant_names_report_the_original_declaration() {
    let result = resolve(&[("app", "tissue State { Ready, Ready(int), }")]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E105");
    assert_eq!(result.lesions[0].reckoning.len(), 1);
}
