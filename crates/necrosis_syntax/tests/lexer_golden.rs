//! Golden tests for the Necrosis lexer (task 3 brief, step 1).
//!
//! Every case named in the brief is covered: the full keyword and operator
//! tables (one per kind), the operator disambiguation cases, every literal
//! form, comments (line, nested block, doc), unicode identifiers, the three
//! error recoveries (each exactly one lesion with a correct span), and the
//! `render_tokens` round-trip over a whitespace-normalized program.

use necrosis_diags::{FileId, Severity};
use necrosis_syntax::{lex, render_tokens, TokenKind};
use TokenKind::*;

const FILE: FileId = FileId(0);

/// Token kinds of a full lex, in order (including the trailing `Eof`).
fn kinds(src: &str) -> Vec<TokenKind> {
    lex(FILE, src).tokens.iter().map(|t| t.kind).collect()
}

/// Token payload texts of a full lex, in order (empty for fixed-spelling
/// kinds, raw lexeme for payload kinds).
fn payloads(src: &str) -> Vec<String> {
    lex(FILE, src)
        .tokens
        .iter()
        .map(|t| t.text.clone())
        .collect()
}

/// Token spans of a full lex as `(start, end)` byte-offset pairs.
fn spans(src: &str) -> Vec<(u32, u32)> {
    lex(FILE, src)
        .tokens
        .iter()
        .map(|t| (t.span.start, t.span.end))
        .collect()
}

// ---------------------------------------------------------------- keywords

/// One row per keyword kind: every keyword lexes to its own kind and to
/// nothing else.
const KEYWORDS: &[(&str, TokenKind)] = &[
    ("rite", Rite),
    ("vessel", Vessel),
    ("mut", Mut),
    ("tissue", Tissue),
    ("graft", Graft),
    ("expose", Expose),
    ("fossil", Fossil),
    ("surface", Surface),
    ("token", Token),
    ("derived", Derived),
    ("ambient", Ambient),
    ("when", When),
    ("impl", Impl),
    ("for", For),
    ("in", In),
    ("while", While),
    ("if", If),
    ("else", Else),
    ("match", Match),
    ("return", Return),
    ("break", Break),
    ("continue", Continue),
    ("as", As),
    ("true", True),
    ("false", False),
];

#[test]
fn keywords_lex_one_per_kind() {
    assert_eq!(KEYWORDS.len(), 25, "the keyword table must stay complete");
    for (src, kind) in KEYWORDS {
        assert_eq!(kinds(src), [*kind, Eof], "keyword `{src}`");
        // Keywords carry no payload: text is the empty lexeme.
        assert_eq!(payloads(src), ["", ""], "keyword `{src}`");
    }
}

#[test]
fn keywords_embedded_in_identifiers_do_not_match() {
    for (src, _) in KEYWORDS {
        let extended = format!("{src}_x");
        assert_eq!(kinds(&extended), [Ident, Eof], "ident `{extended}`");
        let suffixed = format!("{src}ly");
        assert_eq!(kinds(&suffixed), [Ident, Eof], "ident `{suffixed}`");
    }
}

#[test]
fn keywords_are_case_sensitive() {
    assert_eq!(kinds("Rite"), [Ident, Eof]);
    assert_eq!(payloads("Rite"), ["Rite", ""]);
    assert_eq!(kinds("TRUE"), [Ident, Eof]);
}

#[test]
fn lone_underscore_is_an_identifier() {
    assert_eq!(kinds("_"), [Ident, Eof]);
    assert_eq!(payloads("_"), ["_", ""]);
    assert_eq!(kinds("_blood"), [Ident, Eof]);
    assert_eq!(payloads("_blood"), ["_blood", ""]);
}

// ------------------------------------------------------ operators/punctuation

/// One row per operator and punctuation kind.
const OPERATORS: &[(&str, TokenKind)] = &[
    ("+", Plus),
    ("-", Minus),
    ("*", Star),
    ("/", Slash),
    ("%", Percent),
    ("=", Assign),
    ("++", PlusPlus),
    ("==", Eq),
    ("!=", Neq),
    ("<", Lt),
    (">", Gt),
    ("<=", Le),
    (">=", Ge),
    ("&&", AndAnd),
    ("||", OrOr),
    ("!", Bang),
    ("&", Amp),
    ("&mut", AmpMut),
    ("~", Tilde),
    ("->", Arrow),
    ("=>", FatArrow),
    ("::", PathSep),
    ("..", DotDot),
    ("..=", DotDotEq),
    (".", Dot),
    (",", Comma),
    (";", Semi),
    (":", Colon),
    ("?", Question),
    ("(", LParen),
    (")", RParen),
    ("[", LBrack),
    ("]", RBrack),
    ("{", LBrace),
    ("}", RBrace),
    ("|", Pipe),
    ("^", Caret),
    ("<<", Shl),
    (">>", Shr),
];

#[test]
fn operators_lex_one_per_kind() {
    assert_eq!(OPERATORS.len(), 39, "the operator table must stay complete");
    for (src, kind) in OPERATORS {
        assert_eq!(kinds(src), [*kind, Eof], "operator `{src}`");
        // Operators carry no payload: text is the empty lexeme.
        assert_eq!(payloads(src), ["", ""], "operator `{src}`");
    }
}

#[test]
fn bit_operators_munch_beside_their_neighbours() {
    assert_eq!(
        kinds("a||b|c<<d<=e>>f>=g^h"),
        [
            Ident, OrOr, Ident, Pipe, Ident, Shl, Ident, Le, Ident, Shr, Ident, Ge, Ident, Caret,
            Ident, Eof
        ]
    );
}

#[test]
fn plusplus_munches_over_two_pluses() {
    assert_eq!(kinds("a++b"), [Ident, PlusPlus, Ident, Eof]);
}

#[test]
fn separated_pluses_lex_as_two_plus_tokens() {
    assert_eq!(kinds("a + +b"), [Ident, Plus, Plus, Ident, Eof]);
}

#[test]
fn dotdoteq_munches_over_dotdot() {
    assert_eq!(kinds("1..=2"), [Int, DotDotEq, Int, Eof]);
}

#[test]
fn dotdot_munches_over_dot() {
    assert_eq!(kinds("1..2"), [Int, DotDot, Int, Eof]);
}

#[test]
fn single_dot_is_field_access() {
    assert_eq!(kinds("a.b"), [Ident, Dot, Ident, Eof]);
}

#[test]
fn double_colon_is_path_separator() {
    assert_eq!(kinds("a::b"), [Ident, PathSep, Ident, Eof]);
}

#[test]
fn assign_eq_fatarrow_disambiguation() {
    assert_eq!(
        kinds("a == b => c = d"),
        [Ident, Eq, Ident, FatArrow, Ident, Assign, Ident, Eof]
    );
}

#[test]
fn arrow_munches_over_minus() {
    assert_eq!(kinds("a -> -b"), [Ident, Arrow, Minus, Ident, Eof]);
}

#[test]
fn amp_family_disambiguation() {
    assert_eq!(
        kinds("a && b & c &mut d"),
        [Ident, AndAnd, Ident, Amp, Ident, AmpMut, Ident, Eof]
    );
}

#[test]
fn amp_mut_requires_a_word_boundary() {
    // `&mutable` is a reference to an identifier, not `&mut` + `able`.
    assert_eq!(kinds("&mutable"), [Amp, Ident, Eof]);
    assert_eq!(payloads("&mutable"), ["", "mutable", ""]);
    // After `&&`, the `mut` is a plain keyword again.
    assert_eq!(kinds("&&mut"), [AndAnd, Mut, Eof]);
}

#[test]
fn question_and_tilde() {
    assert_eq!(kinds("a?.~b"), [Ident, Question, Dot, Tilde, Ident, Eof]);
}

// ------------------------------------------------------------------ literals

#[test]
fn int_literal() {
    assert_eq!(kinds("42"), [Int, Eof]);
    assert_eq!(payloads("42"), ["42", ""]);
}

#[test]
fn negative_number_is_minus_then_int() {
    assert_eq!(kinds("-7"), [Minus, Int, Eof]);
    assert_eq!(payloads("-7"), ["", "7", ""]);
}

#[test]
fn float_literal() {
    assert_eq!(kinds("3.14"), [Float, Eof]);
    assert_eq!(payloads("3.14"), ["3.14", ""]);
}

#[test]
fn trailing_dot_is_not_a_float() {
    // A float needs at least one digit after the `.`.
    assert_eq!(kinds("1."), [Int, Dot, Eof]);
    assert_eq!(payloads("1."), ["1", "", ""]);
}

#[test]
fn int_underscore_separators_are_kept_raw() {
    assert_eq!(kinds("1_000"), [Int, Eof]);
    assert_eq!(payloads("1_000"), ["1_000", ""]);
}

#[test]
fn string_literal_keeps_quotes_and_escapes_raw() {
    assert_eq!(kinds(r#""he\"llo""#), [Str, Eof]);
    assert_eq!(payloads(r#""he\"llo""#), [r#""he\"llo""#, ""]);
    assert_eq!(spans(r#""he\"llo""#), [(0, 9), (9, 9)]);
}

#[test]
fn empty_string_literal() {
    assert_eq!(kinds(r#""""#), [Str, Eof]);
    assert_eq!(payloads(r#""""#), [r#""""#, ""]);
}

#[test]
fn char_literal_is_raw_multibyte_lexeme() {
    assert_eq!(kinds("'🔥'"), [Char, Eof]);
    assert_eq!(payloads("'🔥'"), ["'🔥'", ""]);
    // Byte offsets: quote + 4-byte glyph + quote.
    assert_eq!(spans("'🔥'"), [(0, 6), (6, 6)]);
}

#[test]
fn char_literal_with_escaped_quote() {
    assert_eq!(kinds(r"'\''"), [Char, Eof]);
    assert_eq!(payloads(r"'\''"), [r"'\''", ""]);
}

#[test]
fn char_literal_payload_is_unvalidated() {
    // Escapes and cardinality are the parser's problem; the lexer hands
    // over the raw lexeme between the quotes.
    assert_eq!(payloads(r"'\n'"), [r"'\n'", ""]);
    assert_eq!(payloads("''"), ["''", ""]);
    assert_eq!(payloads("'ab'"), ["'ab'", ""]);
}

#[test]
fn color_literal_six_digits() {
    assert_eq!(kinds("#C1121F"), [Color, Eof]);
    assert_eq!(payloads("#C1121F"), ["#C1121F", ""]);
}

#[test]
fn color_literal_three_digits() {
    assert_eq!(kinds("#fff"), [Color, Eof]);
    assert_eq!(payloads("#fff"), ["#fff", ""]);
}

#[test]
fn length_literal() {
    assert_eq!(kinds("16px"), [Length, Eof]);
    assert_eq!(payloads("16px"), ["16px", ""]);
}

#[test]
fn duration_literal() {
    assert_eq!(kinds("100ms"), [Duration, Eof]);
    assert_eq!(payloads("100ms"), ["100ms", ""]);
}

#[test]
fn number_suffix_must_match_exactly() {
    // `mx` and `p` are not unit suffixes, so they begin ordinary words.
    assert_eq!(kinds("16mx"), [Int, Ident, Eof]);
    assert_eq!(payloads("16mx"), ["16", "mx", ""]);
    assert_eq!(kinds("16p"), [Int, Ident, Eof]);
}

// ------------------------------------------------------------------ comments

#[test]
fn line_comment_emits_nothing() {
    assert_eq!(kinds("vessel // a note\nx"), [Vessel, Ident, Eof]);
    assert_eq!(payloads("vessel // a note\nx"), ["", "x", ""]);
    assert!(lex(FILE, "vessel // a note\nx").lesions.is_empty());
}

#[test]
fn line_comment_does_not_swallow_the_next_line() {
    assert_eq!(kinds("1 // 2\n+ 3"), [Int, Plus, Int, Eof]);
}

#[test]
fn nested_block_comments_balance() {
    assert_eq!(kinds("a /* /* */ */ b"), [Ident, Ident, Eof]);
    assert!(lex(FILE, "a /* /* */ */ b").lesions.is_empty());
}

#[test]
fn block_comment_swallows_strings_and_slashes() {
    assert_eq!(kinds("a /* \"str\" // */ b"), [Ident, Ident, Eof]);
}

#[test]
fn stray_block_comment_close_is_star_then_slash() {
    assert_eq!(kinds("a /* */ */ b"), [Ident, Star, Slash, Ident, Eof]);
}

#[test]
fn slash_alone_is_division() {
    assert_eq!(kinds("a / b"), [Ident, Slash, Ident, Eof]);
}

#[test]
fn doc_comment_payload_and_span() {
    let src = "/// doc\nx";
    assert_eq!(kinds(src), [Doc, Ident, Eof]);
    assert_eq!(payloads(src), ["doc", "x", ""]);
    // The span covers the whole comment, payload excluded.
    assert_eq!(spans(src), [(0, 7), (8, 9), (9, 9)]);
}

#[test]
fn doc_comment_without_leading_space() {
    assert_eq!(payloads("///doc"), ["doc", ""]);
}

#[test]
fn doc_comment_trims_exactly_one_leading_space() {
    assert_eq!(payloads("///  double"), [" double", ""]);
}

#[test]
fn doc_comment_trims_a_trailing_carriage_return() {
    assert_eq!(payloads("///doc\r\nx"), ["doc", "x", ""]);
}

#[test]
fn plain_double_slash_slash_is_still_a_doc() {
    // `////` is `///` followed by content `/`; the payload rule is uniform.
    assert_eq!(payloads("////"), ["/", ""]);
}

// -------------------------------------------------------- unicode identifiers

#[test]
fn unicode_identifier() {
    let src = "vessel 血: int = 1;";
    assert_eq!(
        kinds(src),
        [Vessel, Ident, Colon, Ident, Assign, Int, Semi, Eof]
    );
    assert_eq!(payloads(src), ["", "血", "", "int", "", "1", "", ""]);
    // Byte offsets: `vessel ` is 7 bytes, 血 is 3 bytes.
    assert_eq!(
        spans(src),
        [
            (0, 6),
            (7, 10),
            (10, 11),
            (12, 15),
            (16, 17),
            (18, 19),
            (19, 20),
            (20, 20)
        ]
    );
}

#[test]
fn ident_with_digits_and_underscores() {
    assert_eq!(payloads("blood_2x"), ["blood_2x", ""]);
}

#[test]
fn emoji_is_not_an_identifier() {
    // Emoji are neither XID_Start nor operators.
    let result = lex(FILE, "🔥");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, Eof);
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(result.lesions[0].code, "E002");
}

// ------------------------------------------------------------------- errors

#[test]
fn unterminated_string_is_one_e001_at_the_opening_quote() {
    let result = lex(FILE, "\"unterminated");
    assert_eq!(kinds("\"unterminated"), [Eof]);
    assert_eq!(result.lesions.len(), 1);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E001");
    assert_eq!(lesion.severity, Severity::Error);
    assert_eq!((lesion.span.start, lesion.span.end), (0, 1));
    assert_eq!(lesion.message, "unterminated string literal");
    assert_eq!(
        lesion.cause.as_deref(),
        Some("the opening `\"` is never closed on this line")
    );
    assert_eq!(
        lesion.prognosis.as_deref(),
        Some("add the closing `\"` before the end of the line")
    );
    assert!(lesion.reckoning.is_empty());
}

#[test]
fn unterminated_string_resumes_on_the_next_line() {
    let src = "\"open\nvessel x";
    assert_eq!(kinds(src), [Vessel, Ident, Eof]);
    let result = lex(FILE, src);
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(result.lesions[0].code, "E001");
    assert_eq!(
        (result.lesions[0].span.start, result.lesions[0].span.end),
        (0, 1)
    );
}

#[test]
fn unterminated_string_with_trailing_backslash() {
    // A backslash before the newline does not extend the literal.
    let src = "\"abc\\\ntrue";
    assert_eq!(kinds(src), [True, Eof]);
    let result = lex(FILE, src);
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(result.lesions[0].code, "E001");
}

#[test]
fn unterminated_char_is_one_e001_at_the_opening_quote() {
    let src = "'abc";
    let result = lex(FILE, src);
    assert_eq!(kinds(src), [Eof]);
    assert_eq!(result.lesions.len(), 1);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E001");
    assert_eq!(lesion.message, "unterminated character literal");
    assert_eq!((lesion.span.start, lesion.span.end), (0, 1));
}

#[test]
fn unterminated_char_resumes_on_the_next_line() {
    let src = "'a\nfalse";
    assert_eq!(kinds(src), [False, Eof]);
    assert_eq!(lex(FILE, src).lesions.len(), 1);
}

#[test]
fn unterminated_block_comment_is_one_e001_at_the_opener() {
    let result = lex(FILE, "/*");
    assert_eq!(kinds("/*"), [Eof]);
    assert_eq!(result.lesions.len(), 1);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E001");
    assert_eq!(lesion.severity, Severity::Error);
    assert_eq!((lesion.span.start, lesion.span.end), (0, 2));
    assert_eq!(lesion.message, "unterminated block comment");
    assert_eq!(
        lesion.cause.as_deref(),
        Some("this `/*` has no matching `*/`")
    );
    assert_eq!(lesion.prognosis.as_deref(), Some("add the matching `*/`"));
    assert!(lesion.reckoning.is_empty());
}

#[test]
fn unterminated_nested_block_comment_is_still_one_lesion() {
    let src = "/* /* vessel";
    let result = lex(FILE, src);
    assert_eq!(kinds(src), [Eof]);
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(result.lesions[0].code, "E001");
    // The lesion points at the outermost `/*`.
    assert_eq!(
        (result.lesions[0].span.start, result.lesions[0].span.end),
        (0, 2)
    );
}

#[test]
fn unknown_char_is_one_e002_with_clinical_tone() {
    let result = lex(FILE, "@");
    assert_eq!(kinds("@"), [Eof]);
    assert_eq!(result.lesions.len(), 1);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E002");
    assert_eq!(lesion.severity, Severity::Error);
    assert_eq!((lesion.span.start, lesion.span.end), (0, 1));
    assert_eq!(lesion.message, "unknown character `@`");
    assert_eq!(lesion.cause.as_deref(), Some("no token starts with `@`"));
    assert_eq!(lesion.prognosis.as_deref(), Some("remove the character"));
    assert!(lesion.reckoning.is_empty());
}

#[test]
fn unknown_char_recovery_skips_exactly_one_char() {
    let src = "vessel @ x";
    assert_eq!(kinds(src), [Vessel, Ident, Eof]);
    let result = lex(FILE, src);
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(
        (result.lesions[0].span.start, result.lesions[0].span.end),
        (7, 8)
    );
}

#[test]
fn unknown_multibyte_char_span_covers_all_bytes() {
    let src = "£";
    let result = lex(FILE, src);
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(result.lesions[0].code, "E002");
    assert_eq!(
        (result.lesions[0].span.start, result.lesions[0].span.end),
        (0, 2)
    );
}

#[test]
fn malformed_color_literal_is_one_e004() {
    let result = lex(FILE, "#12");
    assert_eq!(kinds("#12"), [Eof]);
    assert_eq!(result.lesions.len(), 1);
    let lesion = &result.lesions[0];
    assert_eq!(lesion.code, "E004");
    assert_eq!(lesion.severity, Severity::Error);
    assert_eq!((lesion.span.start, lesion.span.end), (0, 3));
    assert_eq!(lesion.message, "malformed color literal");
    assert_eq!(
        lesion.cause.as_deref(),
        Some("`#` must be followed by 3 or 6 hex digits, found 2")
    );
    assert_eq!(
        lesion.prognosis.as_deref(),
        Some("write `#fff` or `#ffffff`")
    );
    assert!(lesion.reckoning.is_empty());
}

#[test]
fn malformed_color_variants() {
    // Four hex digits is neither 3 nor 6.
    let result = lex(FILE, "#ffff");
    assert_eq!(kinds("#ffff"), [Eof]);
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(
        (result.lesions[0].span.start, result.lesions[0].span.end),
        (0, 5)
    );
    // No hex digits at all still reports E004, not E002.
    let result = lex(FILE, "#zz");
    assert_eq!(result.lesions.len(), 1);
    assert_eq!(result.lesions[0].code, "E004");
    assert_eq!(
        (result.lesions[0].span.start, result.lesions[0].span.end),
        (0, 1)
    );
    // The hex run is consumed; lexing continues after it.
    assert_eq!(kinds("#12px"), [Ident, Eof]);
    assert_eq!(payloads("#12px"), ["px", ""]);
}

#[test]
fn each_error_still_ends_with_a_single_eof() {
    for src in ["\"open", "/* /*", "@", "#1"] {
        let result = lex(FILE, src);
        assert_eq!(
            result.tokens.last().map(|t| t.kind),
            Some(Eof),
            "src `{src}`"
        );
        assert_eq!(result.lesions.len(), 1, "src `{src}`");
    }
}

// ------------------------------------------------------------------ eof/blank

#[test]
fn empty_source_is_a_lone_eof() {
    let result = lex(FILE, "");
    assert_eq!(kinds(""), [Eof]);
    assert_eq!(spans(""), [(0, 0)]);
    assert_eq!(payloads(""), [""]);
    assert!(result.lesions.is_empty());
}

#[test]
fn all_whitespace_is_skipped() {
    assert_eq!(kinds(" \t\r\n \n"), [Eof]);
    assert!(lex(FILE, " \t\r\n \n").lesions.is_empty());
}

#[test]
fn eof_span_starts_where_the_source_ends() {
    let result = lex(FILE, "vessel");
    let eof = result.tokens.last().expect("trailing Eof");
    assert_eq!(eof.kind, Eof);
    assert_eq!((eof.span.start, eof.span.end), (6, 6));
    assert_eq!(eof.text, "");
}

// ------------------------------------------------------------- render_tokens

#[test]
fn render_tokens_joins_with_single_spaces() {
    let result = lex(FILE, "a++b");
    assert_eq!(render_tokens(&result.tokens), "a ++ b");
    let result = lex(FILE, "a  +\t+b");
    assert_eq!(render_tokens(&result.tokens), "a + + b");
}

#[test]
fn render_tokens_puts_doc_comments_on_their_own_line() {
    // A doc payload must not swallow the tokens that follow it, so a Doc
    // token ends its rendered line instead of taking a space separator.
    let result = lex(FILE, "///doc\nvessel");
    assert_eq!(render_tokens(&result.tokens), "///doc\nvessel");
}

#[test]
fn render_tokens_of_nothing_is_empty() {
    assert_eq!(render_tokens(&[]), "");
    let result = lex(FILE, "");
    assert_eq!(render_tokens(&result.tokens), "");
}

#[test]
fn render_tokens_round_trips_a_whitespace_normalized_program() {
    let src = concat!(
        "/// blood header\n",
        "vessel 血: int = 1;\n",
        "vessel s = \"he\\\"llo\";\n",
        "match x { 1..=9 => #fff, _ => '🔥' }\n",
        "graft path::seg as seg;\n",
        "surface blood { width: 16px || 100ms && 3.14 + 'x' }\n",
    );
    let first = lex(FILE, src);
    assert!(first.lesions.is_empty(), "round-trip source must be clean");

    let rendered = render_tokens(&first.tokens);
    let second = lex(FILE, &rendered);
    assert!(
        second.lesions.is_empty(),
        "rendered form must re-lex cleanly"
    );

    // Kinds and payloads survive the whitespace normalization unchanged;
    // spans may legitimately differ.
    let kinds_a: Vec<TokenKind> = first.tokens.iter().map(|t| t.kind).collect();
    let kinds_b: Vec<TokenKind> = second.tokens.iter().map(|t| t.kind).collect();
    assert_eq!(kinds_a, kinds_b);
    let texts_a: Vec<&str> = first.tokens.iter().map(|t| t.text.as_str()).collect();
    let texts_b: Vec<&str> = second.tokens.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts_a, texts_b);

    // Rendering is idempotent: the normalized form is a fixed point.
    assert_eq!(render_tokens(&second.tokens), rendered);
}
