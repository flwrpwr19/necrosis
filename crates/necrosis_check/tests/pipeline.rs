use necrosis_check::{check, Report};
use necrosis_diags::FileId;
use necrosis_resolve::{query::Database, Module};

fn report(sources: &[(&str, &str)]) -> Report {
    let mut database = Database::default();
    let modules: Vec<_> = sources
        .iter()
        .enumerate()
        .map(|(index, (name, source))| {
            let id = FileId(u32::try_from(index).unwrap());
            database.set_source(id, source);
            Module::new(id, [*name])
        })
        .collect();
    check(&mut database, &modules)
}

#[test]
fn spec_design_token_declarations_are_checked() {
    let result = report(&[(
        "theme",
        r#"
        token ink: color = #14120F { dark = #F4F1EA; }
        token paper: color = #F4F1EA { dark = #14120F; }
        token accent: color = #C1121F;
        token space.md: length = 16px;
        token radius.card: length = 12px;
        token type.body: text_style = { font: "Geist Mono", size: 16px, weight: 400, leading: 1.5 };
        token type.heading: text_style = { size: 28px, weight: 600, leading: 1.2 } {
            dark = { size: 30px, weight: 600, leading: 1.2 };
        }
        token motion.fast: duration = 150ms;
    "#,
    )]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert!(
        result.deferred_types.is_empty(),
        "{:?}",
        result.deferred_types
    );
}

#[test]
fn exported_theme_tokens_resolve_in_surface_properties_and_styles() {
    let result = report(&[
        (
            "app",
            r#"graft theme; surface Card {
            padding: token.space.md;
            Text("Hello") style type.body
        }"#,
        ),
        (
            "theme",
            "expose token space.md: length = 16px;
                   expose token type.body: text_style = { size: 16px, weight: 400, leading: 1.5 };",
        ),
    ]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert_eq!(result.deferred_types.len(), 1);
}

#[test]
fn misspelled_token_suggests_a_visible_path() {
    let result = report(&[(
        "app",
        "token space.md: length = 16px;
        surface Card { padding: token.space.mx; }",
    )]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E404");
    assert_eq!(lesion.message, "unknown token `token.space.mx`");
    assert!(lesion
        .prognosis
        .as_ref()
        .unwrap()
        .contains("token.space.md"));
}

#[test]
fn rejects_inconsistent_token_variants_and_non_style_shorthand() {
    let result = report(&[(
        "app",
        r#"
        token ink: color = #14120F { dark = 16px; }
        surface Card { Text("Hello") style ink }
    "#,
    )]);
    assert_eq!(result.lesions.len(), 2, "{:?}", result.lesions);
    assert!(result.lesions.iter().all(|lesion| lesion.code == "E201"));
}

#[test]
fn token_lookup_keeps_private_declarations_private() {
    let result = report(&[
        (
            "app",
            "graft theme; surface Card { padding: token.space.hidden; }",
        ),
        ("theme", "token space.hidden: length = 16px;"),
    ]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E404");
    assert!(result.lesions[0].prognosis.is_none());
}

#[test]
fn local_token_precedes_imports_and_has_the_declared_type() {
    let result = report(&[
        (
            "app",
            "graft theme; token accent: color = #112233;
            surface Card { derived shade: color = token.accent; }",
        ),
        ("theme", "expose token accent: length = 16px;"),
    ]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
}

#[test]
fn tokens_do_not_shadow_types_or_ordinary_values() {
    let result = report(&[(
        "app",
        r"
        token color: color = #112233;
        token ink: color = #332211;
        rite ink() -> int { return 7; }
        rite main() -> int { return ink(); }
        surface Card { derived shade: color = token.color; }
    ",
    )]);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert_eq!(result.deferred_types.len(), 1);
}

#[test]
fn conflicting_imported_tokens_report_both_declarations() {
    let result = report(&[
        (
            "app",
            "graft one; graft two; surface Card { background: token.ink; }",
        ),
        ("one", "expose token ink: color = #112233;"),
        ("two", "expose token ink: color = #332211;"),
    ]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].reckoning.len(), 2);
    assert_eq!(result.lesions[0].message, "ambiguous token `token.ink`");
}

#[test]
fn imported_surface_alias_uses_the_original_signature() {
    let result = report(&[
        (
            "app",
            r#"graft components::Label as Caption;
            surface View { Caption(text: "Good") Caption(text: false) }"#,
        ),
        (
            "components",
            "expose surface Label(text: str) { Text(text) }",
        ),
    ]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E201");
    assert_eq!(lesion.reckoning[0].file, FileId(1));
}

#[test]
fn resolution_errors_are_reported_once_and_block_dependent_stages() {
    let result = report(&[
        ("a", "rite main() { missing; vessel wrong: int = true; }"),
        ("b", "rite other() { undeclared; }"),
    ]);
    assert!(result.has_errors());
    assert_eq!(
        result
            .lesions
            .iter()
            .map(|lesion| (lesion.span.file.0, lesion.code.as_str()))
            .collect::<Vec<_>>(),
        [(0, "E101"), (1, "E101")]
    );
}

#[test]
fn type_errors_stop_ownership_analysis() {
    let result = report(&[("a", "rite main() { vessel unread: int = true; }")]);
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E201");
}

#[test]
fn coverage_reports_deferred_type_regions_and_ownership_bodies() {
    let result = report(&[(
        "app",
        "surface UI {} rite main() { vessel _closure = rite() {}; }",
    )]);
    assert!(!result.has_errors());
    assert_eq!(result.deferred_types.len(), 1);
    assert_eq!(result.deferred_ownership.len(), 1);
}

#[test]
fn clean_tomes_have_no_errors_or_deferred_regions() {
    let result = report(&[
        (
            "app",
            "graft math::increment; rite main() -> int { return increment(1); }",
        ),
        (
            "math",
            "expose rite increment(value: int) -> int { return value + 1; }",
        ),
    ]);
    assert!(!result.has_errors(), "{:?}", result.lesions);
    assert!(result.deferred_types.is_empty());
    assert!(result.deferred_ownership.is_empty());
}

#[test]
fn global_ownership_is_disclosed_as_partial() {
    let result = report(&[(
        "app",
        "vessel global = 0; rite main() { vessel mut n = 1; vessel _view = &mut n; }",
    )]);
    assert!(!result.has_errors(), "{:?}", result.lesions);
    assert_eq!(result.deferred_ownership.len(), 1);
}

#[test]
fn syntax_errors_stop_resolution_across_tomes() {
    let result = report(&[
        ("app", "graft lib::run; rite main() { run(); }"),
        ("lib", "expose rite run( {}"),
    ]);
    assert!(result.has_errors());
    assert_eq!(result.lesions.len(), 1, "{:?}", result.lesions);
    assert_eq!(result.lesions[0].code, "E003");
    assert_eq!(result.lesions[0].span.file, FileId(1));
}

#[test]
fn verified_program_retains_the_resolved_tree_and_inferred_types() {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(file, "expose rite main() -> int { return 1; }");
    let modules = [Module::new(file, ["app"])];
    let program = necrosis_check::verify(&mut database, &modules).unwrap();
    let necrosis_resolve::Target::Symbol(main) = program.resolved().exports(file)["main"] else {
        panic!("expected rite symbol");
    };
    assert_eq!(
        program.inferred().symbol(main).unwrap().to_string(),
        "fn() -> int"
    );
    assert!(program.report().lesions.is_empty());
}

#[test]
fn verified_program_rejects_both_kinds_of_deferred_analysis() {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(file, "surface View {} vessel global = 1;");
    let modules = [Module::new(file, ["app"])];
    let partial = necrosis_check::verify(&mut database, &modules).unwrap_err();
    assert!(!partial.has_errors());
    assert_eq!(partial.deferred_types.len(), 1);
    assert_eq!(partial.deferred_ownership.len(), 1);
}

#[test]
fn verify_rejects_a_requested_module_without_source() {
    let mut database = Database::default();
    let file = FileId(9);
    let modules = [Module::new(file, ["missing"])];
    let report = necrosis_check::verify(&mut database, &modules).unwrap_err();
    assert!(report.has_errors());
    assert_eq!(report.missing_sources, [file]);
}
