//! Lexing and parsing for Necrosis `.nc` sources: tokens and the AST.
//!
//! The lexer is a single pass over the source with recovery at the lexeme
//! level. The parser arrives in a later task.

#![deny(unsafe_code)]

mod lexer;
mod token;

pub use lexer::{lex, render_tokens, LexResult};
pub use token::{Token, TokenKind};
