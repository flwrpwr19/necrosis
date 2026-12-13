//! Lexing and parsing for Necrosis `.nc` sources: tokens and the AST.
//!
//! The lexer is a single pass over the source with recovery at the lexeme
//! level. The parser builds the AST with error recovery.

#![deny(unsafe_code)]

mod ast;
mod lexer;
mod parser;
mod templates;
mod token;

pub use ast::*;
pub use lexer::{lex, render_tokens, LexResult};
pub use parser::{parse_tome, property_site, ParseResult, PropertySite};
pub use templates::{format_fragments, interpolation_paths, text_template, TextTemplate};
pub use token::{Token, TokenKind};
