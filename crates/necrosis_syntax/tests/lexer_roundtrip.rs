//! Round-trip property: any sequence of tokens rendered to source and
//! lexed again must yield the same kinds and payloads.
//!
//! This is the task-4 property test. The generator only produces tokens
//! that are legal on their own, so a failure always points at
//! `render_tokens` or `lex`, never at an intentionally malformed lexeme.

use necrosis_diags::{FileId, Span};
use necrosis_syntax::{lex, render_tokens, Token, TokenKind};
use proptest::prelude::*;
use TokenKind::*;

const FILE: FileId = FileId(0);

/// Keywords, excluded from generated identifiers so they lex back as
/// keywords rather than `Ident`.
const KEYWORDS: &[&str] = &[
    "rite", "vessel", "mut", "tissue", "graft", "expose", "fossil", "surface", "token", "derived",
    "ambient", "when", "impl", "for", "in", "while", "if", "else", "match", "return", "break",
    "continue", "as", "true", "false",
];

/// Every fixed-spelling token the generator may emit.
fn fixed_kinds() -> Vec<TokenKind> {
    vec![
        Rite, Vessel, Mut, Tissue, Graft, Expose, Fossil, Surface, Token, Derived, Ambient, When,
        Impl, For, In, While, If, Else, Match, Return, Break, Continue, As, True, False, Plus,
        Minus, Star, Slash, Percent, Assign, PlusPlus, Eq, Neq, Lt, Gt, Le, Ge, AndAnd, OrOr, Bang,
        Amp, AmpMut, Tilde, Arrow, FatArrow, PathSep, DotDot, DotDotEq, Dot, Comma, Semi, Colon,
        Question, LParen, RParen, LBrack, RBrack, LBrace, RBrace, Pipe, Caret, Shl, Shr,
    ]
}

/// `v`-prefixed identifiers never collide with the keyword table.
fn ident() -> impl Strategy<Value = String> {
    "v[a-z0-9_]{0,6}".prop_filter("not a keyword", |s| !KEYWORDS.contains(&s.as_str()))
}

fn int() -> impl Strategy<Value = String> {
    "[0-9]{1,6}"
}

fn float() -> impl Strategy<Value = String> {
    "[0-9]{1,4}\\.[0-9]{1,4}"
}

fn string_lit() -> impl Strategy<Value = String> {
    "[A-Za-z0-9 ]{0,8}".prop_map(|body| format!("\"{body}\""))
}

fn char_lit() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("'a'".to_owned()),
        Just("'Z'".to_owned()),
        Just("'0'".to_owned()),
        Just("'🔥'".to_owned()),
        Just("'\\n'".to_owned()),
    ]
}

fn color() -> impl Strategy<Value = String> {
    prop_oneof![
        "[0-9A-Fa-f]{3}".prop_map(|hex| format!("#{hex}")),
        "[0-9A-Fa-f]{6}".prop_map(|hex| format!("#{hex}")),
    ]
}

fn length() -> impl Strategy<Value = String> {
    "[0-9]{1,4}".prop_map(|n| format!("{n}px"))
}

fn duration() -> impl Strategy<Value = String> {
    "[0-9]{1,4}".prop_map(|n| format!("{n}ms"))
}

/// Doc payloads never start with a space: `render_tokens` writes `///` and
/// the lexer strips at most one leading space, so an initial space would
/// not round-trip.
fn doc() -> impl Strategy<Value = String> {
    "[A-Za-z][A-Za-z0-9 ]{0,10}"
}

fn token() -> impl Strategy<Value = (TokenKind, String)> {
    prop_oneof![
        ident().prop_map(|s| (Ident, s)),
        int().prop_map(|s| (Int, s)),
        float().prop_map(|s| (Float, s)),
        string_lit().prop_map(|s| (Str, s)),
        char_lit().prop_map(|s| (Char, s)),
        color().prop_map(|s| (Color, s)),
        length().prop_map(|s| (Length, s)),
        duration().prop_map(|s| (Duration, s)),
        doc().prop_map(|s| (Doc, s)),
        prop::sample::select(fixed_kinds()).prop_map(|kind| (kind, String::new())),
    ]
}

fn as_tokens(parts: &[(TokenKind, String)]) -> Vec<Token> {
    parts
        .iter()
        .map(|(kind, text)| Token {
            kind: *kind,
            span: Span {
                file: FILE,
                start: 0,
                end: 0,
            },
            text: text.clone(),
        })
        .collect()
}

proptest! {
    #[test]
    fn roundtrip_preserves_kinds_and_payloads(parts in prop::collection::vec(token(), 0..24)) {
        let rendered = render_tokens(&as_tokens(&parts));
        let result = lex(FILE, &rendered);

        prop_assert!(
            result.lesions.is_empty(),
            "lexing rendered tokens produced lesions: {:?}\nsource: {rendered:?}",
            result.lesions
        );

        let mut expected: Vec<(TokenKind, String)> = parts.clone();
        expected.push((Eof, String::new()));

        let actual: Vec<(TokenKind, String)> = result
            .tokens
            .iter()
            .map(|t| (t.kind, t.text.clone()))
            .collect();

        prop_assert_eq!(actual, expected, "source: {:?}", rendered);
    }
}
