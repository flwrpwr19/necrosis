use necrosis_diags::FileId;
use necrosis_syntax::{parse_tome, Expr, Pattern, Stmt, TomeItem};

#[test]
fn parses_qualified_record_pattern_with_shorthand_and_nested_tuple() {
    let parsed = parse_tome(
        FileId(0),
        "rite f(a: T) { match a { model::Point { value, flags: (true, _), } => 1, } }",
    );
    assert!(parsed.lesions.is_empty(), "{:?}", parsed.lesions);
    let TomeItem::Rite(rite) = &parsed.tome.items[0].node else {
        panic!("expected a rite");
    };
    let Stmt::Match(node) = &rite.body.as_ref().unwrap().stmts[0].node else {
        panic!("expected a match");
    };
    assert_eq!(
        node.arms[0].pattern,
        Pattern::Struct(
            vec!["model".into(), "Point".into()],
            vec![
                ("value".into(), Pattern::Binding("value".into())),
                (
                    "flags".into(),
                    Pattern::Tuple(vec![Pattern::Literal(Expr::Bool(true)), Pattern::Wildcard]),
                ),
            ],
        ),
    );
}

#[test]
fn malformed_record_field_points_at_closing_brace() {
    let source = "rite f(a: T) { match a { Point { value: } => 1, _ => 0, } }";
    let parsed = parse_tome(FileId(0), source);
    assert!(
        parsed.lesions.iter().any(|lesion| {
            lesion.code == "E003"
                && &source[lesion.span.start as usize..lesion.span.end as usize] == "}"
        }),
        "{:?}",
        parsed.lesions
    );
}

fn vessel(source: &str) -> necrosis_syntax::ParseResult {
    parse_tome(FileId(0), &format!("rite f() {{ {source} }}"))
}

#[test]
fn a_vessel_unpacks_nested_tuples() {
    let parsed = vessel("vessel mut (a, (_, b)): T = pair;");
    assert!(parsed.lesions.is_empty(), "{:?}", parsed.lesions);
    let TomeItem::Rite(rite) = &parsed.tome.items[0].node else {
        panic!("expected a rite");
    };
    let Stmt::Unpack(decl) = &rite.body.as_ref().unwrap().stmts[0].node else {
        panic!("expected a tuple vessel");
    };
    assert!(decl.mutable && decl.ty.is_some());
    assert_eq!(decl.pattern.bindings(), ["a", "b"]);
    assert_eq!(
        decl.pattern,
        Pattern::Tuple(vec![
            Pattern::Binding("a".into()),
            Pattern::Tuple(vec![Pattern::Wildcard, Pattern::Binding("b".into())]),
        ])
    );
}

#[test]
fn a_vessel_tuple_accepts_only_shapes_that_always_match() {
    for source in [
        "vessel () = pair;",
        "vessel (a) = pair;",
        "vessel (a, 1) = pair;",
        "vessel (a, Some(b)) = pair;",
        "vessel (a, b);",
    ] {
        let parsed = vessel(source);
        assert!(!parsed.lesions.is_empty(), "{source}");
        assert!(
            parsed.lesions.iter().all(|lesion| lesion.code == "E003"),
            "{source}: {:?}",
            parsed.lesions
        );
    }
}
