use necrosis_diags::FileId;
use necrosis_syntax::{parse_tome, TokenKind, TomeItem, Type};

#[test]
fn parses_shared_and_exclusive_regions_without_losing_names() {
    let parsed = parse_tome(
        FileId(0),
        "rite select(a: &'first str, b: &'second mut str) -> &'first str { return a; }",
    );
    assert!(parsed.lesions.is_empty(), "{:?}", parsed.lesions);
    let TomeItem::Rite(rite) = &parsed.tome.items[0].node else {
        panic!("expected rite");
    };
    let bindings = rite
        .params
        .iter()
        .map(|param| &param.ty)
        .chain(rite.ret.iter());
    let names = bindings.map(|ty| {
        let Type::RegionRef {
            lifetime, mutable, ..
        } = ty
        else {
            panic!("expected named reference");
        };
        (lifetime.as_str(), *mutable)
    });
    assert_eq!(
        names.collect::<Vec<_>>(),
        [("first", false), ("second", true), ("first", false)]
    );
}

#[test]
fn borrowed_character_literals_still_lex_as_characters() {
    let lexed = necrosis_syntax::lex(FileId(0), "&'a' &'🔥' &'\\''");
    assert!(lexed.lesions.is_empty(), "{:?}", lexed.lesions);
    assert_eq!(
        lexed
            .tokens
            .iter()
            .map(|token| token.kind)
            .collect::<Vec<_>>(),
        [
            TokenKind::Amp,
            TokenKind::Char,
            TokenKind::Amp,
            TokenKind::Char,
            TokenKind::Amp,
            TokenKind::Char,
            TokenKind::Eof
        ]
    );
}

#[test]
fn missing_tissue_after_named_region_recovers_at_next_rite() {
    let parsed = parse_tome(FileId(0), "rite bad(a: &'outer) {} rite later() {}");
    assert_eq!(parsed.lesions[0].code, "E003");
    assert!(parsed
        .tome
        .items
        .iter()
        .any(|item| matches!(&item.node, TomeItem::Rite(rite) if rite.name == "later")));
}
