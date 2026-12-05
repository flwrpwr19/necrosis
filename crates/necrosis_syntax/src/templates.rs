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
