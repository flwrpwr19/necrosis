/// Parse a literal format template into the text before, between, and after its placeholders.
///
/// # Errors
/// Reports malformed braces and mismatches between placeholder and argument counts.
pub fn format_fragments(template: &str, argument_count: usize) -> Result<Vec<String>, String> {
    let mut fragments = Vec::new();
    let mut fragment = String::new();
    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' | '}' if chars.next_if_eq(&ch).is_some() => fragment.push(ch),
            '{' if chars.next_if_eq(&'}').is_some() => {
                fragments.push(std::mem::take(&mut fragment));
            }
            '{' => return Err("unsupported opening brace in format template".into()),
            '}' => return Err("unmatched closing brace in format template".into()),
            _ => fragment.push(ch),
        }
    }
    let placeholders = fragments.len();
    if placeholders != argument_count {
        let placeholder_label = if placeholders == 1 {
            "placeholder"
        } else {
            "placeholders"
        };
        let argument_label = if argument_count == 1 {
            "argument"
        } else {
            "arguments"
        };
        return Err(format!("format template has {placeholders} {placeholder_label} but {argument_count} {argument_label}"));
    }
    fragments.push(fragment);
    Ok(fragments)
}

/// Text between interpolated binding paths, with escaped braces decoded.
pub struct TextTemplate<'a> {
    pub literals: Vec<String>,
    pub paths: Vec<Vec<&'a str>>,
}

/// Split a Text literal into literal text and interpolated binding paths.
///
/// # Errors
/// Reports unmatched braces and placeholders other than dotted binding paths.
pub fn text_template(template: &str) -> Result<TextTemplate<'_>, &'static str> {
    use crate::lexer::{is_ident_continue, is_ident_start};

    let mut paths = Vec::new();
    let mut literals = Vec::new();
    let mut literal = String::new();
    let mut chars = template.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        match ch {
            '{' | '}' if chars.next_if(|&(_, next)| next == ch).is_some() => literal.push(ch),
            '{' => {
                let (end, _) = chars
                    .find(|&(_, ch)| matches!(ch, '{' | '}'))
                    .filter(|&(_, ch)| ch == '}')
                    .ok_or("unclosed Text interpolation")?;
                let path: Vec<_> = template[start + 1..end].split('.').collect();
                if !path.iter().all(|name| {
                    let mut chars = name.chars();
                    chars.next().is_some_and(is_ident_start) && chars.all(is_ident_continue)
                }) {
                    return Err("Text interpolation expects a binding or dotted field path");
                }
                paths.push(path);
                literals.push(std::mem::take(&mut literal));
            }
            '}' => return Err("unmatched closing brace in Text interpolation"),
            _ => literal.push(ch),
        }
    }
    literals.push(literal);
    Ok(TextTemplate { literals, paths })
}

/// Extract the binding and field names referenced by a Text string literal.
///
/// # Errors
/// Reports unmatched braces and malformed binding paths.
pub fn interpolation_paths(template: &str) -> Result<Vec<Vec<&str>>, &'static str> {
    Ok(text_template(template)?.paths)
}
