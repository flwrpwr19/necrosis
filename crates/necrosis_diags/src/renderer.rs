//! The pathology-report renderer (spec §7.3).

use crate::lesion::{Lesion, Severity};
use crate::source_map::{SourceMap, Span};

/// ANSI SGR sequence for the ERROR label (red `#C1121F`).
const ERROR_RED: &str = "\x1b[38;2;193;18;31m";
/// ANSI SGR sequence for the Warning label (yellow).
const WARNING_YELLOW: &str = "\x1b[33m";
/// ANSI SGR sequence for the Note label (ash).
const NOTE_ASH: &str = "\x1b[90m";
/// ANSI SGR reset sequence.
const RESET: &str = "\x1b[0m";

/// Longest span, in characters, that still earns one caret per character.
const MAX_CARETS: usize = 40;

/// Renders lesions as human-readable pathology reports.
#[derive(Debug, Clone, Copy)]
pub struct Renderer {
    /// When `true`, the severity label is wrapped in an ANSI SGR sequence.
    /// Color is emission-only; it never changes the report's shape.
    pub color: bool,
}

// `&self` is fixed by the phase-0 interface; clippy would prefer a 1-byte
// Renderer passed by value.
#[allow(clippy::trivially_copy_pass_by_ref)]
impl Renderer {
    /// Renders every lesion as one report; multiple reports are separated
    /// by a blank line.
    #[must_use]
    pub fn render(&self, sm: &SourceMap, lesions: &[Lesion]) -> String {
        lesions
            .iter()
            .map(|lesion| self.render_lesion(sm, lesion))
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn render_lesion(&self, sm: &SourceMap, lesion: &Lesion) -> String {
        let span = lesion.span;
        let (line, col) = sm.line_col(span.file, span.start);
        let name = sm.name(span.file);
        let code = &lesion.code;
        let (label, sgr) = match lesion.severity {
            Severity::Error => ("ERROR", ERROR_RED),
            Severity::Warning => ("Warning", WARNING_YELLOW),
            Severity::Note => ("Note", NOTE_ASH),
        };
        let header = if self.color {
            format!("{sgr}{label}{RESET} [lesion: {name}:{line}:{col}: {code}]")
        } else {
            format!("{label} [lesion: {name}:{line}:{col}: {code}]")
        };
        let message = &lesion.message;
        let mut lines = vec![header, format!("  {message}")];
        if let Some(cause) = &lesion.cause {
            lines.push(format!("  cause: {cause}"));
        }
        if let Some(prognosis) = &lesion.prognosis {
            lines.push(format!("  prognosis: {prognosis}"));
        }
        lines.push(String::new());
        lines.extend(excerpt(sm, span));
        if !lesion.reckoning.is_empty() {
            lines.push(String::new());
            lines.push("  reckoning:".to_owned());
            let frames = lesion
                .reckoning
                .iter()
                .map(|frame| {
                    let (frame_line, _) = sm.line_col(frame.file, frame.start);
                    let frame_name = sm.name(frame.file);
                    if code == "E306" {
                        let end = frame.end.saturating_sub(1).max(frame.start);
                        let (end_line, _) = sm.line_col(frame.file, end);
                        if end_line > frame_line {
                            return format!("{frame_name}:{frame_line}–{end_line}");
                        }
                    }
                    format!("{frame_name}:{frame_line}")
                })
                .collect::<Vec<_>>()
                .join(" \u{2192} ");
            lines.push(format!("    {frames}"));
        }
        lines.join("\n")
    }
}

/// The source excerpt for `span`: its start line, plus a caret line with
/// one `^` beneath each character the span covers on that line.
///
/// Spans that spill past the line's content (onto a later line) or stretch
/// past [`MAX_CARETS`] characters collapse to a single caret under the
/// first character, followed by `...` when the span continues on a later
/// line. Columns count characters, so a multi-byte glyph gets exactly one
/// caret, aligned under it.
fn excerpt(sm: &SourceMap, span: Span) -> Vec<String> {
    let (line, col) = sm.line_col(span.file, span.start);
    let source = sm.line_text(span.file, line);
    let gutter = format!("    {line} | ");
    let caret_prefix = format!("{}| ", " ".repeat(gutter.len() - 2));

    let start_char = (col - 1) as usize;
    // Consume the span's bytes character by character for as long as they
    // stay on this line; anything left over continues elsewhere.
    let mut remaining = (span.end.saturating_sub(span.start)) as usize;
    let mut carets = 0;
    for ch in source.chars().skip(start_char) {
        let width = ch.len_utf8();
        if width > remaining {
            break;
        }
        carets += 1;
        remaining -= width;
    }
    let continues = remaining > 0;
    let carets = if continues || carets > MAX_CARETS {
        1
    } else {
        carets.max(1)
    };

    let mut mark = format!(
        "{caret_prefix}{}{}",
        " ".repeat(start_char),
        "^".repeat(carets)
    );
    if continues {
        mark.push_str("...");
    }
    vec![format!("{gutter}{source}"), mark]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lesion::{Lesion, Severity};
    use crate::source_map::{FileId, SourceMap, Span};

    fn lesion(severity: Severity, code: &str, start: u32, end: u32) -> Lesion {
        Lesion {
            severity,
            code: code.to_owned(),
            span: Span {
                file: FileId(0),
                start,
                end,
            },
            message: "message".to_owned(),
            cause: None,
            reckoning: Vec::new(),
            prognosis: None,
        }
    }

    fn map_with(text: &str) -> SourceMap {
        let mut sm = SourceMap::new();
        sm.add_file("a.nc", text);
        sm
    }

    #[test]
    fn empty_slice_renders_empty_string() {
        assert_eq!(Renderer { color: false }.render(&map_with("x\n"), &[]), "");
    }

    #[test]
    fn color_wraps_the_severity_label_only() {
        let sm = map_with("vessel x: int = ;\n");
        for (severity, label, sgr) in [
            (Severity::Error, "ERROR", "\x1b[38;2;193;18;31m"),
            (Severity::Warning, "Warning", "\x1b[33m"),
            (Severity::Note, "Note", "\x1b[90m"),
        ] {
            let lesions = [lesion(severity, "X000", 16, 17)];
            let report = Renderer { color: true }.render(&sm, &lesions);
            assert!(report.starts_with(&format!("{sgr}{label}\x1b[0m [lesion: a.nc:1:17: X000]")));
            // exactly one SGR pair: the severity label, nothing else
            assert_eq!(report.matches('\x1b').count(), 2);
        }
    }

    #[test]
    fn multi_digit_line_numbers_keep_the_gutter_aligned() {
        let sm = map_with("a\na\na\na\na\na\na\na\na\nvessel x: int = ;\n");
        // the `;` on line 10: nine "a\n" lines precede it
        let lesions = [lesion(Severity::Error, "E001", 34, 35)];
        let report = Renderer { color: false }.render(&sm, &lesions);
        assert!(report.contains("    10 | vessel x: int = ;\n       |                 ^"));
    }

    #[test]
    fn wide_spans_collapse_to_one_caret() {
        // 60 characters on a single line: past the cap, so a single caret.
        let text = "x".repeat(60) + "\n";
        let sm = map_with(&text);
        let lesions = [lesion(Severity::Error, "E001", 0, 60)];
        let report = Renderer { color: false }.render(&sm, &lesions);
        assert!(report.ends_with("      | ^"));
    }

    #[test]
    fn spans_crossing_a_line_break_point_and_ellipsis() {
        let sm = map_with("one\ntwo\n");
        // covers "ne\ntw": starts on line 1 and continues on line 2
        let lesions = [lesion(Severity::Error, "E001", 1, 5)];
        let report = Renderer { color: false }.render(&sm, &lesions);
        assert!(report.contains("    1 | one\n      |  ^..."));
    }

    #[test]
    fn zero_width_spans_still_point_somewhere() {
        let sm = map_with("vessel x: int = ;\n");
        let lesions = [lesion(Severity::Note, "N000", 16, 16)];
        let report = Renderer { color: false }.render(&sm, &lesions);
        assert!(report.ends_with("      |                 ^"));
    }
}
