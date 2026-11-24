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
