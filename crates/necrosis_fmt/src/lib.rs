//! Canonical formatting of Necrosis sources, preserving literal spelling and comments.
#![deny(unsafe_code)]

mod files;
mod layout;

pub use files::format_paths;

use necrosis_diags::FileId;
use necrosis_syntax::{lex, parse_tome};

/// Format a single tome.
/// # Errors
/// Returns the first syntax diagnostic if the input cannot be parsed.
pub fn format_source(source: &str) -> Result<String, String> {
    let file = FileId(0);
    let parsed = parse_tome(file, source);
    if let Some(error) = parsed.lesions.first() {
        return Err(format!(
            "{} at byte {}: {}",
            error.code, error.span.start, error.message
        ));
    }
    let tokens = lex(file, source).tokens;
    Ok(layout::format(source, &tokens, &parsed.tome))
}
