use necrosis_diags::FileId;
use necrosis_syntax::{parse_tome, BinOp, Expr, Stmt, TomeItem, UnaryOp};

#[test]
fn precedence_and_associativity() {
    let result = parse_tome(FileId(0), "rite f() { a = b = c + d * e; }");
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    let TomeItem::Rite(rite) = &result.tome.items[0].node else {
        panic!("expected rite")
    };
    let Stmt::Expr(Expr::Binary(BinOp::Assign, a, rhs)) =
        &rite.body.as_ref().unwrap().stmts[0].node
    else {
        panic!("expected assignment")
    };
    assert_eq!(**a, Expr::Ident("a".into()));
    let Expr::Binary(BinOp::Assign, b, rhs) = rhs.as_ref() else {
        panic!("expected nested assignment")
    };
    assert_eq!(**b, Expr::Ident("b".into()));
    let Expr::Binary(BinOp::Add, _, rhs) = rhs.as_ref() else {
        panic!("expected addition")
    };
    assert!(matches!(**rhs, Expr::Binary(BinOp::Mul, _, _)));
}

/// The expression of `rite f() { <source>; }`, fully parenthesized.
fn grouping(source: &str) -> String {
    fn group(expr: &Expr) -> String {
        match expr {
            Expr::Int(value) => value.to_string(),
            Expr::Ident(name) => name.clone(),
            Expr::Unary(UnaryOp::Ref, inner) => format!("(ref {})", group(inner)),
            Expr::Binary(op, left, right) => {
                format!("({} {op:?} {})", group(left), group(right))
            }
            Expr::Call(callee, args) => {
                let args: Vec<_> = args.iter().map(group).collect();
                format!("{}[{}]", group(callee), args.join(", "))
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    let result = parse_tome(FileId(0), &format!("rite f() {{ {source}; }}"));
    assert!(result.lesions.is_empty(), "{source}: {:?}", result.lesions);
    let TomeItem::Rite(rite) = &result.tome.items[0].node else {
        panic!("expected rite")
    };
    let Stmt::Expr(expr) = &rite.body.as_ref().unwrap().stmts[0].node else {
        panic!("expected an expression")
    };
    group(expr)
}

#[test]
fn bit_operators_bind_between_comparisons_and_sums() {
    for (source, expected) in [
        ("a & b", "(a BitAnd b)"),
        ("a & 1 == 0", "((a BitAnd 1) Eq 0)"),
        ("a < b | c", "(a Lt (b BitOr c))"),
        (
            "a | b ^ c & d << e + f",
            "(a BitOr (b BitXor (c BitAnd (d Shl (e Add f)))))",
        ),
        (
            "a + b >> c & d ^ e | f",
            "(((((a Add b) Shr c) BitAnd d) BitXor e) BitOr f)",
        ),
        ("a >> b << c", "((a Shr b) Shl c)"),
        ("a | b | c", "((a BitOr b) BitOr c)"),
        ("a ^ b ^ c", "((a BitXor b) BitXor c)"),
        ("a & b & c", "((a BitAnd b) BitAnd c)"),
        ("a || b | c && d", "(a Or ((b BitOr c) And d))"),
    ] {
        assert_eq!(grouping(source), expected, "{source}");
    }
}

#[test]
fn an_ampersand_is_an_operator_between_operands_and_a_reference_before_one() {
    for (source, expected) in [
        ("f(&b)", "f[(ref b)]"),
        ("a & &b", "(a BitAnd (ref b))"),
        ("a & & b", "(a BitAnd (ref b))"),
        ("a | &b", "(a BitOr (ref b))"),
        ("&a & b", "((ref a) BitAnd b)"),
    ] {
        assert_eq!(grouping(source), expected, "{source}");
    }
}

#[test]
fn recovers_at_statement_and_tome_boundaries() {
    let source = "rite broken() {\n    vessel x = ;\n    return 42;\n}\n::\nrite valid() {}";
    let result = parse_tome(FileId(7), source);
    assert_eq!(result.lesions.len(), 2);
    assert_eq!(result.tome.items.len(), 2);
    let TomeItem::Rite(first) = &result.tome.items[0].node else {
        panic!("expected rite")
    };
    assert_eq!(
        first
            .body
            .as_ref()
            .unwrap()
            .stmts
            .iter()
            .map(|stmt| &stmt.node)
            .collect::<Vec<_>>(),
        [&Stmt::Return(Some(Expr::Int(42)))]
    );
    for (lesion, unexpected) in result.lesions.iter().zip([";", "::"]) {
        assert_eq!(lesion.code, "E003");
        assert_eq!(lesion.span.file, FileId(7));
        assert_eq!(
            &source[lesion.span.start as usize..lesion.span.end as usize],
            unexpected
        );
    }
}

#[test]
fn deeply_nested_input_reports_a_lesion() {
    for expr in [
        format!("{}x{}", "(".repeat(2_000), ")".repeat(2_000)),
        format!("{}x", "!".repeat(2_000)),
        format!("x{}", ".x".repeat(2_000)),
        format!("{}0", "0+".repeat(2_000)),
    ] {
        let result = parse_tome(FileId(0), &format!("rite f() {{ {expr}; }}"));
        assert!(result
            .lesions
            .iter()
            .any(|lesion| lesion.message.contains("limit exceeded")));
    }
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(512))]
    #[test]
    fn parser_reports_in_bounds_utf8_spans(
        tokens in proptest::collection::vec(
            proptest::sample::select(vec![
                "rite", "impl", "expose", "return", "surface", "graft", "for",
                "if", "else", "match", "é", "{" , "}", "(", ")", "[", "]", "!",
                "1", "?", ":", ";", ",", "=>", "=",
            ]),
            0..128,
        ),
    ) {
        let source = format!("rite f() {{ {} }}", tokens.join(" "));
        let result = parse_tome(FileId(0), &source);
        for lesion in result.lesions {
            let start = lesion.span.start as usize;
            let end = lesion.span.end as usize;
            proptest::prop_assert!(start <= end && end <= source.len());
            proptest::prop_assert!(source.is_char_boundary(start) && source.is_char_boundary(end));
        }
    }
}

macro_rules! bad_tome {
    ($test:ident, $name:literal, $start:literal, $end:literal) => {
        #[test]
        fn $test() {
            let source = include_str!(concat!("cases/negative/", $name, ".nc"));
            let parsed = parse_tome(FileId(0), source);
            assert_eq!(parsed.lesions.len(), 1, "{:?}", parsed.lesions);
            let lesion = &parsed.lesions[0];
            assert_eq!(lesion.code, "E003");
            assert_eq!((lesion.span.start, lesion.span.end), ($start, $end));
        }
    };
}
bad_tome!(unknown_item, "unknown-item", 0, 7);
bad_tome!(missing_rite_name, "missing-rite-name", 5, 6);
bad_tome!(missing_rite_body, "missing-rite-body", 9, 10);
bad_tome!(missing_block_close, "missing-block-close", 20, 20);
bad_tome!(wrong_return_arrow, "wrong-return-arrow", 9, 11);
bad_tome!(missing_parameter_colon, "missing-parameter-colon", 9, 12);
bad_tome!(missing_parameter_type, "missing-parameter-type", 10, 11);
bad_tome!(unclosed_parameters, "unclosed-parameters", 14, 15);
bad_tome!(missing_field_comma, "missing-field-comma", 21, 22);
bad_tome!(missing_tissue_name, "missing-tissue-name", 7, 8);
bad_tome!(missing_graft_path, "missing-graft-path", 6, 7);
bad_tome!(missing_graft_segment, "missing-graft-segment", 11, 12);
bad_tome!(missing_graft_alias, "missing-graft-alias", 17, 18);
bad_tome!(missing_impl_type, "missing-impl-type", 5, 6);
bad_tome!(missing_vessel_name, "missing-vessel-name", 7, 8);
bad_tome!(missing_initializer, "missing-initializer", 11, 12);
bad_tome!(missing_fossil_value, "missing-fossil-value", 16, 17);
bad_tome!(missing_return_semicolon, "missing-return-semicolon", 20, 21);
bad_tome!(
    missing_continue_semicolon,
    "missing-continue-semicolon",
    20,
    21
);
bad_tome!(unclosed_call, "unclosed-call", 16, 17);
bad_tome!(invalid_pattern, "invalid-pattern", 21, 23);
bad_tome!(missing_arm_arrow, "missing-arm-arrow", 23, 24);
bad_tome!(bare_path_separator, "bare-path-separator", 0, 2);
bad_tome!(missing_token_value, "missing-token-value", 25, 26);
bad_tome!(
    missing_surface_property_colon,
    "missing-surface-property-colon",
    23,
    28
);

#[test]
fn parses_theme_and_surface_forms() {
    let source = r#"
        token ink: color = #123 { dark = #fff; }
        token type.body: text_style = { size: 16px, weight: 400 };
        surface Panel {
            ambient scheme: Scheme = Scheme::dark {
                when width < 600px { padding: token.space.sm; }
                derived parity: str = if n % 2 == 0 { "even" } else { "odd" };
                vessel mut n = 1_000;
                Text(parity) style type.body {
                    color: ambient(scheme).foreground,
                    opacity: 0.7,
                }
            }
        }
    "#;
    let result = parse_tome(FileId(0), source);
    assert!(result.lesions.is_empty(), "{:?}", result.lesions);
    assert_eq!(result.tome.items.len(), 3);
    let TomeItem::Token(token) = &result.tome.items[0].node else {
        panic!("expected token")
    };
    assert_eq!(token.value, Expr::Color(0x11_22_33));
}

#[test]
fn renders_parser_lesion() {
    let mut sources = necrosis_diags::SourceMap::new();
    let source = "rite f() {\n    return 1\n}\n";
    let file = sources.add_file("src/main.nc", source);
    let parsed = parse_tome(file, source);
    let rendered = necrosis_diags::Renderer { color: false }.render(&sources, &parsed.lesions);
    insta::assert_snapshot!(rendered);
}

#[test]
fn parses_graft_receivers_and_implementations() {
    let source = r"
        graft std::io as output;
        graft Iterable {
            tissue Item;
            rite next(&mut self) -> Option;
        }
        expose tissue Counter { value: int, }
        impl Counter {
            rite reset(&mut self) { self.value = 0; }
        }
        impl Iterable for Counter {
            rite next(&mut self) -> Option {
                while self.value < 3 {
                    self.value = self.value + 1;
                    if self.value == 2 { continue; } else if self.value == 3 { break; }
                }
                for value in 1..=3 { output::println(value); }
                return Some(self.value);
            }
        }
    ";
    let parsed = parse_tome(FileId(0), source);
    assert!(parsed.lesions.is_empty(), "{:?}", parsed.lesions);
    assert_eq!(parsed.tome.items.len(), 5);
}

#[test]
fn missing_brace_keeps_the_next_rite() {
    let parsed = parse_tome(FileId(0), "rite first() { return; rite second() {}");
    assert_eq!(parsed.lesions.len(), 1);
    assert_eq!(parsed.tome.items.len(), 1);
    let TomeItem::Rite(rite) = &parsed.tome.items[0].node else {
        panic!("expected rite")
    };
    assert_eq!(rite.name, "second");
}

#[test]
fn rejects_integer_magnitudes_outside_signed_64_bit_range() {
    for literal in ["9223372036854775808", "-9223372036854775809"] {
        let source = format!("rite read() -> int {{ return {literal}; }}");
        let result = parse_tome(FileId(0), &source);
        let error = &result.lesions[0];
        assert_eq!(error.code, "E003");
        assert_eq!(error.message, "numeric literal is out of range");
        assert_eq!(
            &source[error.span.start as usize..error.span.end as usize],
            literal.trim_start_matches('-')
        );
    }
}
