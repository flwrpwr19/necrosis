//! Tokens: the lexer's output vocabulary.
//!
//! A token carries its kind, its byte span in the source, and a payload.
//! Fixed-spelling tokens (keywords, operators, punctuation) carry an empty
//! payload; the spelling lives in the source and in [`TokenKind::spelling`].
//! Value tokens carry their raw lexeme so the parser can unescape it later.

// `Token` in `token.rs` is the natural name; the module is an implementation
// detail and the type is re-exported at the crate root.
#![allow(clippy::module_name_repetitions)]

use necrosis_diags::Span;

/// Every token the Necrosis lexer can produce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    // literals/values
    Ident,
    Int,
    Float,
    Str,
    Char,
    Lifetime,
    Color,
    Length,
    Duration,
    Doc,
    Eof,
    // keywords
    Rite,
    Culture,
    Extern,
    Vessel,
    Mut,
    Tissue,
    Graft,
    Expose,
    Fossil,
    Surface,
    Token,
    Derived,
    Ambient,
    When,
    Impl,
    For,
    In,
    While,
    If,
    Else,
    Match,
    Return,
    Break,
    Continue,
    As,
    True,
    False,
    // operators/punctuation
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    PlusPlus,
    Eq,
    Neq,
    Lt,
    Gt,
    Le,
    Ge,
    AndAnd,
    OrOr,
    Bang,
    Amp,
    AmpMut,
    Tilde,
    Arrow,
    FatArrow,
    PathSep,
    DotDot,
    DotDotEq,
    Dot,
    Comma,
    Semi,
    Colon,
    Question,
    LParen,
    RParen,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    Pipe,
    Caret,
    Shl,
    Shr,
}

impl TokenKind {
    /// The fixed source spelling of this kind, or `None` for kinds that
    /// carry their spelling as a payload.
    #[must_use]
    pub fn spelling(self) -> Option<&'static str> {
        let spelling = match self {
            TokenKind::Rite => "rite",
            TokenKind::Culture => "culture",
            TokenKind::Extern => "extern",
            TokenKind::Vessel => "vessel",
            TokenKind::Mut => "mut",
            TokenKind::Tissue => "tissue",
            TokenKind::Graft => "graft",
            TokenKind::Expose => "expose",
            TokenKind::Fossil => "fossil",
            TokenKind::Surface => "surface",
            TokenKind::Token => "token",
            TokenKind::Derived => "derived",
            TokenKind::Ambient => "ambient",
            TokenKind::When => "when",
            TokenKind::Impl => "impl",
            TokenKind::For => "for",
            TokenKind::In => "in",
            TokenKind::While => "while",
            TokenKind::If => "if",
            TokenKind::Else => "else",
            TokenKind::Match => "match",
            TokenKind::Return => "return",
            TokenKind::Break => "break",
            TokenKind::Continue => "continue",
            TokenKind::As => "as",
            TokenKind::True => "true",
            TokenKind::False => "false",
            TokenKind::Plus => "+",
            TokenKind::Minus => "-",
            TokenKind::Star => "*",
            TokenKind::Slash => "/",
            TokenKind::Percent => "%",
            TokenKind::Assign => "=",
            TokenKind::PlusPlus => "++",
            TokenKind::Eq => "==",
            TokenKind::Neq => "!=",
            TokenKind::Lt => "<",
            TokenKind::Gt => ">",
            TokenKind::Le => "<=",
            TokenKind::Ge => ">=",
            TokenKind::AndAnd => "&&",
            TokenKind::OrOr => "||",
            TokenKind::Bang => "!",
            TokenKind::Amp => "&",
            TokenKind::AmpMut => "&mut",
            TokenKind::Tilde => "~",
            TokenKind::Arrow => "->",
            TokenKind::FatArrow => "=>",
            TokenKind::PathSep => "::",
            TokenKind::DotDot => "..",
            TokenKind::DotDotEq => "..=",
            TokenKind::Dot => ".",
            TokenKind::Comma => ",",
            TokenKind::Semi => ";",
            TokenKind::Colon => ":",
            TokenKind::Question => "?",
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBrack => "[",
            TokenKind::RBrack => "]",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::Pipe => "|",
            TokenKind::Caret => "^",
            TokenKind::Shl => "<<",
            TokenKind::Shr => ">>",
            TokenKind::Ident
            | TokenKind::Int
            | TokenKind::Float
            | TokenKind::Str
            | TokenKind::Char
            | TokenKind::Lifetime
            | TokenKind::Color
            | TokenKind::Length
            | TokenKind::Duration
            | TokenKind::Doc
            | TokenKind::Eof => return None,
        };
        Some(spelling)
    }
}

/// One lexical unit: kind, byte span, and raw payload where applicable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub text: String,
}

impl Token {
    /// Decode a color lexeme to 24-bit RGB, expanding shorthand colors.
    #[must_use]
    pub fn color_value(&self) -> Option<u32> {
        if self.kind != TokenKind::Color {
            return None;
        }
        let hex = self.text.strip_prefix('#')?;
        let value = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            3 => Some(
                (((value >> 8) * 17) << 16)
                    | ((((value >> 4) & 15) * 17) << 8)
                    | ((value & 15) * 17),
            ),
            6 => Some(value),
            _ => None,
        }
    }
}
