//! The Necrosis lexer: one pass over the source, recovery included.
//!
//! The lexer produces a flat token stream ending in exactly one [`Eof`] and
//! collects [`Lesion`]s for the three lexical failures: an unterminated
//! string, character, or block comment (`E001`), an unknown character
//! (`E002`), and a malformed color literal (`E004`). Recovery always
//! resumes on the next line or after the offending character, so a broken
//! lexeme never hides the rest of the file.
//!
//! [`Eof`]: TokenKind::Eof

use necrosis_diags::{FileId, Lesion, Severity, Span};
use unicode_ident::{is_xid_continue, is_xid_start};

use crate::token::{Token, TokenKind};

/// The lexer's output: every token, including the trailing `Eof`, plus
/// every lesion found on the way.
#[derive(Debug, Clone)]
pub struct LexResult {
    pub tokens: Vec<Token>,
    pub lesions: Vec<Lesion>,
}

/// Lexes one source file.
///
/// The input is never rejected wholesale: errors become lesions and the
/// token stream still ends with `Eof`.
#[must_use]
pub fn lex(file: FileId, src: &str) -> LexResult {
    let mut lexer = Lexer::new(file, src);
    lexer.run();
    LexResult {
        tokens: lexer.tokens,
        lesions: lexer.lesions,
    }
}

/// Renders tokens back to source, normalized to single spaces.
///
/// doc comments end their line, and the trailing `Eof` is omitted. This is
/// the round-trip form used by the property test: lexing the rendered text
/// must yield the same kinds and payloads.
#[must_use]
pub fn render_tokens(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut after_doc = false;

    for token in tokens {
        if token.kind == TokenKind::Eof {
            continue;
        }

        if token.kind == TokenKind::Doc {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str("///");
            out.push_str(&token.text);
            after_doc = true;
            continue;
        }

        if after_doc {
            out.push('\n');
            after_doc = false;
        } else if !out.is_empty() {
            out.push(' ');
        }

        match token.kind.spelling() {
            Some(spelling) if token.text.is_empty() => out.push_str(spelling),
            _ => out.push_str(&token.text),
        }
    }

    out
}

/// One row per keyword, checked in identifier position.
const KEYWORDS: &[(&str, TokenKind)] = &[
    ("rite", TokenKind::Rite),
    ("culture", TokenKind::Culture),
    ("extern", TokenKind::Extern),
    ("vessel", TokenKind::Vessel),
    ("mut", TokenKind::Mut),
    ("tissue", TokenKind::Tissue),
    ("graft", TokenKind::Graft),
    ("expose", TokenKind::Expose),
    ("fossil", TokenKind::Fossil),
    ("surface", TokenKind::Surface),
    ("token", TokenKind::Token),
    ("derived", TokenKind::Derived),
    ("ambient", TokenKind::Ambient),
    ("when", TokenKind::When),
    ("impl", TokenKind::Impl),
    ("for", TokenKind::For),
    ("in", TokenKind::In),
    ("while", TokenKind::While),
    ("if", TokenKind::If),
    ("else", TokenKind::Else),
    ("match", TokenKind::Match),
    ("return", TokenKind::Return),
    ("break", TokenKind::Break),
    ("continue", TokenKind::Continue),
    ("as", TokenKind::As),
    ("true", TokenKind::True),
    ("false", TokenKind::False),
];

/// Fixed-spelling operators, longest first so maximal munch falls out of
/// the order. `&`, `/`, and comments are handled before this table.
const OPERATORS: &[(&str, TokenKind)] = &[
    ("..=", TokenKind::DotDotEq),
    ("++", TokenKind::PlusPlus),
    ("==", TokenKind::Eq),
    ("!=", TokenKind::Neq),
    ("<=", TokenKind::Le),
    (">=", TokenKind::Ge),
    ("&&", TokenKind::AndAnd),
    ("||", TokenKind::OrOr),
    ("<<", TokenKind::Shl),
    (">>", TokenKind::Shr),
    ("->", TokenKind::Arrow),
    ("=>", TokenKind::FatArrow),
    ("::", TokenKind::PathSep),
    ("..", TokenKind::DotDot),
    ("+", TokenKind::Plus),
    ("-", TokenKind::Minus),
    ("*", TokenKind::Star),
    ("%", TokenKind::Percent),
    ("|", TokenKind::Pipe),
    ("^", TokenKind::Caret),
    ("=", TokenKind::Assign),
    ("<", TokenKind::Lt),
    (">", TokenKind::Gt),
    ("!", TokenKind::Bang),
    ("~", TokenKind::Tilde),
    (".", TokenKind::Dot),
    (",", TokenKind::Comma),
    (";", TokenKind::Semi),
    (":", TokenKind::Colon),
    ("?", TokenKind::Question),
    ("(", TokenKind::LParen),
    (")", TokenKind::RParen),
    ("[", TokenKind::LBrack),
    ("]", TokenKind::RBrack),
    ("{", TokenKind::LBrace),
    ("}", TokenKind::RBrace),
];

fn keyword(text: &str) -> Option<TokenKind> {
    KEYWORDS
        .iter()
        .find(|(word, _)| *word == text)
        .map(|(_, kind)| *kind)
}

pub(crate) fn is_ident_start(c: char) -> bool {
    c == '_' || is_xid_start(c)
}

pub(crate) fn is_ident_continue(c: char) -> bool {
    c == '_' || is_xid_continue(c)
}

struct Lexer<'a> {
    file: FileId,
    src: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    lesions: Vec<Lesion>,
}

impl<'a> Lexer<'a> {
    fn new(file: FileId, src: &'a str) -> Self {
        Self {
            file,
            src,
            pos: 0,
            tokens: Vec::new(),
            lesions: Vec::new(),
        }
    }

    fn run(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.bump();
                continue;
            }

            match c {
                '/' => self.slash(),
                '"' => self.string(),
                '\'' => {
                    if !self.lifetime() {
                        self.character();
                    }
                }
                '#' => self.color(),
                '&' => self.ampersand(),
                _ if c.is_ascii_digit() => self.number(),
                _ if is_ident_start(c) => self.ident(),
                _ => self.operator(),
            }
        }

        let at = self.span(self.pos, self.pos);
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            span: at,
            text: String::new(),
        });
    }

    /* ----------------------------------------------------- cursor ---- */

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.src[self.pos..].chars().nth(n)
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span {
            file: self.file,
            start: Self::offset(start),
            end: Self::offset(end),
        }
    }

    fn offset(at: usize) -> u32 {
        u32::try_from(at).expect("source length exceeds u32 bytes")
    }

    /* ---------------------------------------------------- emit ---- */

    fn push_fixed(&mut self, kind: TokenKind, start: usize) {
        self.tokens.push(Token {
            kind,
            span: self.span(start, self.pos),
            text: String::new(),
        });
    }

    fn push_payload(&mut self, kind: TokenKind, start: usize, text: &str) {
        self.tokens.push(Token {
            kind,
            span: self.span(start, self.pos),
            text: text.to_owned(),
        });
    }

    fn lesion(
        &mut self,
        code: &str,
        start: usize,
        end: usize,
        message: &str,
        cause: Option<&str>,
        prognosis: Option<&str>,
    ) {
        self.lesions.push(Lesion {
            severity: Severity::Error,
            code: code.to_owned(),
            span: self.span(start, end),
            message: message.to_owned(),
            cause: cause.map(ToOwned::to_owned),
            reckoning: Vec::new(),
            prognosis: prognosis.map(ToOwned::to_owned),
        });
    }

    /* -------------------------------------------------- lexemes ---- */

    fn slash(&mut self) {
        if self.rest().starts_with("///") {
            self.doc_comment();
        } else if self.rest().starts_with("//") {
            self.line_comment();
        } else if self.rest().starts_with("/*") {
            self.block_comment();
        } else {
            let start = self.pos;
            self.bump();
            self.push_fixed(TokenKind::Slash, start);
        }
    }

    fn line_comment(&mut self) {
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            self.bump();
        }
    }

    fn doc_comment(&mut self) {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            self.bump();
        }

        let raw = &self.src[start..self.pos];
        let mut payload = &raw[3..];
        if let Some(stripped) = payload.strip_suffix('\r') {
            payload = stripped;
        }
        if let Some(stripped) = payload.strip_prefix(' ') {
            payload = stripped;
        }

        self.tokens.push(Token {
            kind: TokenKind::Doc,
            span: self.span(start, self.pos),
            text: payload.to_owned(),
        });
    }

    fn block_comment(&mut self) {
        let start = self.pos;
        self.pos += 2;
        let mut depth = 1usize;

        while depth > 0 {
            if self.rest().starts_with("/*") {
                self.pos += 2;
                depth += 1;
            } else if self.rest().starts_with("*/") {
                self.pos += 2;
                depth -= 1;
            } else if self.bump().is_none() {
                self.lesion(
                    "E001",
                    start,
                    start + 2,
                    "unterminated block comment",
                    Some("this `/*` has no matching `*/`"),
                    Some("add the matching `*/`"),
                );
                return;
            }
        }
    }

    fn string(&mut self) {
        let start = self.pos;
        self.pos += 1;

        loop {
            match self.peek() {
                Some('"') => {
                    self.pos += 1;
                    let text = self.src[start..self.pos].to_owned();
                    self.push_payload(TokenKind::Str, start, &text);
                    return;
                }
                Some('\\') => {
                    self.pos += 1;
                    if !matches!(self.peek(), Some(c) if c != '\n') {
                        self.unterminated("string", start);
                        return;
                    }
                    self.bump();
                }
                Some('\n') | None => {
                    self.unterminated("string", start);
                    return;
                }
                Some(_) => {
                    self.bump();
                }
            }
        }
    }

    fn lifetime(&mut self) -> bool {
        if !matches!(
            self.tokens.last().map(|token| token.kind),
            Some(TokenKind::Amp)
        ) {
            return false;
        }
        let start = self.pos;
        let after_quote = &self.src[start + 1..];
        if !after_quote.starts_with(is_ident_start) {
            return false;
        }
        let name_end = after_quote
            .find(|c| !is_ident_continue(c))
            .unwrap_or(after_quote.len());
        if after_quote[name_end..].starts_with('\'') {
            return false;
        }
        self.pos = start + 1 + name_end;
        self.push_payload(TokenKind::Lifetime, start, &self.src[start..self.pos]);
        true
    }

    fn character(&mut self) {
        let start = self.pos;
        self.pos += 1;

        loop {
            match self.peek() {
                Some('\'') => {
                    self.pos += 1;
                    let text = self.src[start..self.pos].to_owned();
                    self.push_payload(TokenKind::Char, start, &text);
                    return;
                }
                Some('\\') => {
                    self.pos += 1;
                    if !matches!(self.peek(), Some(c) if c != '\n') {
                        self.unterminated("character", start);
                        return;
                    }
                    self.bump();
                }
                Some('\n') | None => {
                    self.unterminated("character", start);
                    return;
                }
                Some(_) => {
                    self.bump();
                }
            }
        }
    }

    fn unterminated(&mut self, what: &str, start: usize) {
        self.lesion(
            "E001",
            start,
            start + 1,
            &format!("unterminated {what} literal"),
            Some(&format!(
                "the opening `{}` is never closed on this line",
                if what == "string" { '"' } else { '\'' }
            )),
            Some(&format!(
                "add the closing `{}` before the end of the line",
                if what == "string" { '"' } else { '\'' }
            )),
        );
    }

    fn color(&mut self) {
        let start = self.pos;
        self.pos += 1;

        let digits_start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_hexdigit()) {
            self.bump();
        }
        let digits = self.pos - digits_start;

        if digits == 3 || digits == 6 {
            let text = self.src[start..self.pos].to_owned();
            self.push_payload(TokenKind::Color, start, &text);
        } else {
            self.lesion(
                "E004",
                start,
                self.pos,
                "malformed color literal",
                Some(&format!(
                    "`#` must be followed by 3 or 6 hex digits, found {digits}"
                )),
                Some("write `#fff` or `#ffffff`"),
            );
        }
    }

    fn number(&mut self) {
        let start = self.pos;
        self.digits();

        let mut kind = TokenKind::Int;
        if self.peek() == Some('.') && matches!(self.peek_at(1), Some(c) if c.is_ascii_digit()) {
            kind = TokenKind::Float;
            self.pos += 1;
            self.digits();
        }

        if let Some((unit, unit_kind)) = self.number_unit() {
            kind = unit_kind;
            self.pos += unit.len();
        }

        let text = self.src[start..self.pos].to_owned();
        self.push_payload(kind, start, &text);
    }

    fn digits(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '_') {
            self.bump();
        }
    }

    fn number_unit(&self) -> Option<(&'static str, TokenKind)> {
        for (unit, kind) in [("px", TokenKind::Length), ("ms", TokenKind::Duration)] {
            if self.rest().starts_with(unit) {
                let after = self.src[self.pos + unit.len()..].chars().next();
                if !matches!(after, Some(c) if is_ident_continue(c)) {
                    return Some((unit, kind));
                }
            }
        }
        None
    }

    fn ident(&mut self) {
        let start = self.pos;
        self.bump();
        while matches!(self.peek(), Some(c) if is_ident_continue(c)) {
            self.bump();
        }

        let text = &self.src[start..self.pos];
        match keyword(text) {
            Some(kind) => self.push_fixed(kind, start),
            None => self.push_payload(TokenKind::Ident, start, text),
        }
    }

    fn ampersand(&mut self) {
        let start = self.pos;
        let after_mut = if self.rest().starts_with("&mut") {
            self.src[self.pos + 4..].chars().next()
        } else {
            None
        };

        if self.rest().starts_with("&mut") && !matches!(after_mut, Some(c) if is_ident_continue(c))
        {
            self.pos += 4;
            self.push_fixed(TokenKind::AmpMut, start);
        } else if self.rest().starts_with("&&") {
            self.pos += 2;
            self.push_fixed(TokenKind::AndAnd, start);
        } else {
            self.pos += 1;
            self.push_fixed(TokenKind::Amp, start);
        }
    }

    fn operator(&mut self) {
        let start = self.pos;

        for (spelling, kind) in OPERATORS {
            if self.rest().starts_with(spelling) {
                self.pos += spelling.len();
                self.push_fixed(*kind, start);
                return;
            }
        }

        let Some(c) = self.bump() else {
            return;
        };
        self.lesion(
            "E002",
            start,
            self.pos,
            &format!("unknown character `{c}`"),
            Some(&format!("no token starts with `{c}`")),
            Some("remove the character"),
        );
    }
}
