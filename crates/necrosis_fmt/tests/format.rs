use necrosis_fmt::{format_paths, format_source};
use proptest::prelude::*;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn canonical(before: &str, after: &str) {
    let formatted = format_source(before).unwrap();
    assert_eq!(formatted, after);
    assert_eq!(format_source(&formatted).unwrap(), after);
}

#[test]
fn nested_blocks_and_comments() {
    canonical("/// Hello\nrite  main( ){// note\nvessel x=1+2;    // sum\nif x>0{return;} }",
        "/// Hello\nrite main() { // note\n    vessel x = 1 + 2; // sum\n    if x > 0 {\n        return;\n    }\n}\n");
}

#[test]
fn preserves_escaped_literals_and_nested_comments() {
    canonical(
        r#"fossil TEXT:str= "quoted \" //hi /*" /* nested /* inner */ ok */;"#,
        "fossil TEXT: str = \"quoted \\\" //hi /*\" /* nested /* inner */ ok */;\n",
    );
}

#[test]
fn bit_operators_are_spaced_and_references_are_not() {
    canonical(
        "rite f(){vessel x=a&b|c<<1^d>>2;g(&a,a& &b,(a)&b,v[0]&b);}",
        "rite f() {\n    vessel x = a & b | c << 1 ^ d >> 2;\n    g(&a, a & &b, (a) & b, v[0] & b);\n}\n",
    );
    canonical(
        "rite f(){vessel x=(a|b)&c;vessel y=1<<(2+3);}",
        "rite f() {\n    vessel x = (a | b) & c;\n    vessel y = 1 << (2 + 3);\n}\n",
    );
    // A reference may follow the block that ends a statement.
    canonical(
        "rite f(){if a{b();}\n&c;}",
        "rite f() {\n    if a {\n        b();\n    }\n    &c;\n}\n",
    );
}

#[test]
fn lists_and_trailing_commas() {
    canonical(
        "tissue T{A(int,str),B}",
        "tissue T {\n    A(int, str),\n    B,\n}\n",
    );
}

#[test]
fn properties_and_attached_comments_precede_children() {
    canonical("surface A(){Column{Text(\"hi\") // child\n // decoration\n padding:2px}}",
        "surface A() {\n    Column {\n        // decoration\n        padding: 2px;\n        Text(\"hi\") // child\n    }\n}\n");
}

#[test]
fn local_bindings_keep_their_order() {
    canonical("surface A(){Text(\"a\") derived pad:length=2px;Text(\"b\") padding:pad}",
        "surface A() {\n    Text(\"a\")\n    derived pad: length = 2px;\n    padding: pad;\n    Text(\"b\")\n}\n");
}

#[test]
fn check_mode_is_read_only_and_overlapping_paths_are_deduplicated() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("input.nc");
    let paths = [dir.path().to_owned(), file.clone()];
    fs::write(&file, "rite  main(){}").unwrap();
    assert_eq!(format_paths(&paths, true).unwrap(), [file.clone()]);
    assert_eq!(fs::read_to_string(&file).unwrap(), "rite  main(){}");
    assert_eq!(format_paths(&paths, false).unwrap(), [file]);
    assert!(format_paths(&paths, true).unwrap().is_empty());
}

#[test]
fn syntax_failure_leaves_batch_intact() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("a.nc");
    fs::write(&good, "rite good(){}").unwrap();
    fs::write(dir.path().join("b.nc"), "rite broken(").unwrap();
    assert!(format_paths(&[dir.path().to_owned()], false)
        .unwrap_err()
        .contains("b.nc"));
    assert_eq!(fs::read_to_string(good).unwrap(), "rite good(){}");
}

fn sources(dir: &Path, result: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_symlink()
            || matches!(
                path.file_name().and_then(|s| s.to_str()),
                Some("target" | "node_modules" | "dist" | ".necrosis" | ".git")
            )
        {
            continue;
        }
        if path.is_dir() {
            sources(&path, result);
        } else if path.extension().is_some_and(|ext| ext == "nc") {
            result.push(path);
        }
    }
}

#[test]
fn corpus_reparses_and_is_idempotent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in [
        "demo",
        "crates/necrosis_driver",
        "crates/necrosis_syntax/tests/cases/positive",
        "website/src/examples",
    ] {
        sources(&root.join(dir), &mut files);
    }
    for path in files {
        let source = fs::read_to_string(&path).unwrap();
        let formatted =
            format_source(&source).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(
            format_source(&formatted)
                .unwrap_or_else(|e| panic!("{} after formatting: {e}", path.display())),
            formatted,
            "{}",
            path.display()
        );
    }
}

#[test]
fn standard_library_diff_stays_small() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../necrosis_driver/stdlib");
    let mut files = Vec::new();
    sources(&dir, &mut files);
    for path in files {
        let source = fs::read_to_string(&path).unwrap();
        let formatted = format_source(&source).unwrap();
        let additions = formatted
            .lines()
            .filter(|l| !source.lines().any(|s| s == *l))
            .count();
        assert!(
            additions <= 8,
            "{} added {additions} unfamiliar lines",
            path.display()
        );
    }
}

proptest! {
    #[test]
    fn expression_whitespace_is_idempotent(values in prop::collection::vec(-999i32..999, 1..20), gap in "[ \t\n]{0,6}") {
        let expr = values.iter().map(ToString::to_string).collect::<Vec<_>>().join(&format!("{gap}+{gap}"));
        let source = format!("rite f()->int{{return {expr};}}");
        let once = format_source(&source).unwrap();
        prop_assert_eq!(format_source(&once).unwrap(), once);
    }

    #[test]
    fn arbitrary_inputs_are_stable_on_success(source in ".{0,160}") {
        if let Ok(once) = format_source(&source) {
            prop_assert_eq!(format_source(&once), Ok(once));
        }
    }
}

proptest! {
    #[test]
    fn surface_items_and_comments_stay_idempotent(
        rows in prop::collection::vec((
            prop_oneof![Just("Text(value)"), Just("padding: 2px;"), Just("Column { Text(value) padding: 2px }"), Just("derived n: int = 1;")],
            prop_oneof![Just(" "), Just(" // trailing\n"), Just("\n// leading\n"), Just(" /* inline */ "), Just("\n\n")]), 1..12)
    ) {
        let mut body = String::new();
        for (item, gap) in rows { body.push_str(item); body.push_str(gap); }
        let input = format!("surface X(value: str) {{{body}}}");
        let once = format_source(&input).unwrap();
        prop_assert_eq!(format_source(&once), Ok(once));
    }
}

fn lexemes(source: &str) -> Vec<(necrosis_syntax::TokenKind, &str)> {
    let result = necrosis_syntax::lex(necrosis_diags::FileId(0), source);
    assert!(result.lesions.is_empty());
    result
        .tokens
        .iter()
        .map(|token| {
            (
                token.kind,
                &source[token.span.start as usize..token.span.end as usize],
            )
        })
        .collect()
}

fn fossil_value(source: &str) -> necrosis_syntax::Expr {
    let parsed = necrosis_syntax::parse_tome(necrosis_diags::FileId(0), source);
    assert!(parsed.lesions.is_empty());
    let necrosis_syntax::TomeItem::Fossil(fossil) =
        parsed.tome.items.into_iter().next().unwrap().node
    else {
        panic!("expected a fossil")
    };
    fossil.value
}

// Comparing both decoded expressions and raw lexemes catches precedence
// changes as well as spelling changes that disappear during lowering.
macro_rules! expression_round_trip {
    ($($name:ident: $expr:expr),+ $(,)?) => {$(
        #[test]
        fn $name() {
            let source = format!("fossil VALUE: int = {};", $expr);
            let formatted = format_source(&source).unwrap();
            assert_eq!(lexemes(&source), lexemes(&formatted));
            assert_eq!(fossil_value(&source), fossil_value(&formatted));
        }
    )+};
}

expression_round_trip! {
    lexical_spaced_borrows: "& &mut x",
    lexical_mutable_reference: "&mut value",
    lexical_deep_dereference: "* *pointer",
    lexical_borrowed_index: "&a [ i ]",
    lexical_dereference_product: "a * *p",
    lexical_negative_product: "-a * -b",
    lexical_negated_difference: "a - -b",
    lexical_logical_negation: "! !flag",
    lexical_boolean_operators: "a&& !b || c",
    lexical_owned_value: "~value",
    lexical_string_concat: r#""a"++"b""#,
    lexical_character_escape: r"'\n'",
    lexical_unicode_string: r#""é / * // λ""#,
    lexical_escaped_quote: r#""\" /* quoted */""#,
    lexical_unicode_identifier: "用量 + 1",
    lexical_color: "#EdF5ee",
    lexical_duration: "1_000ms",
    lexical_fractional_duration: "0.125ms",
    lexical_length: "2_00px",
    lexical_fractional_length: "0.5px",
    lexical_integer_spelling: "0_09",
    lexical_range: "0 .. 10",
    lexical_inclusive_range: "0 ..= 10",
    lexical_precedence: "(a+b)*(c-d)",
    lexical_nested_call: "f(a, g ( b , c ))",
    lexical_path_index: "data :: values [i+1]",
    lexical_method_try: "data . lookup(key) ?",
    lexical_tuple: "(a, b, c)",
    lexical_array: "[a, b, c]",
    lexical_struct: "Sample { label: x, count: 1 }",
    lexical_nested_record: "Point { x: pair.x, y: pair.y }",
    lexical_doc_like_literal: r#""/// doc""#,
    lexical_inline_comments: "a/* between */+/* shared /* nested */ here */b",
}

#[test]
fn contextual_style_element_preserves_the_child_sequence() {
    canonical(
        "surface X(){Label padding:1px; style()}",
        "surface X() {\n    Label\n    padding: 1px;\n    style()\n}\n",
    );
}

#[test]
fn nested_surface_order_preserves_bindings_comments_and_children() {
    canonical("surface X(){Row{First /*first*/ Second /*second*/ fill:1;pad:2;} Footer color:3;}",
        "surface X() {\n    color: 3;\n    Row {\n        fill: 1;\n        pad: 2;\n        First /*first*/\n        Second /*second*/\n    }\n    Footer\n}\n");
}

#[test]
fn malformed_corpus_is_rejected_with_parser_diagnostics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../necrosis_syntax/tests/cases/negative");
    let mut files = Vec::new();
    sources(&dir, &mut files);
    for path in files {
        let source = fs::read_to_string(path).unwrap();
        let parsed = necrosis_syntax::parse_tome(necrosis_diags::FileId(0), &source);
        assert!(format_source(&source)
            .unwrap_err()
            .contains(&parsed.lesions[0].code));
    }
}
