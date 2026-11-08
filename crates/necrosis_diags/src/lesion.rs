//! Lesions: the compiler's diagnostic vocabulary.

use crate::source_map::Span;

/// How serious a lesion is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Compilation cannot proceed.
    Error,
    /// Suspicious code that still compiles.
    Warning,
    /// Context attached to another lesion.
    Note,
}

/// One pathology finding: what went wrong, where, and how to treat it.
///
/// The fields mirror the pathology-report sections of spec §7.3: `code` is
/// the registry id (`E0xxx` syntax, `E1xxx` resolve, `E2xxx` types,
/// `E3xxx` borrow, `E4xxx` semantics, `W8xxx` autopsy), `cause` and
/// `prognosis` are optional elaborations, and `reckoning` is the stack of
/// related locations that led to the lesion, rendered in order.
#[derive(Debug, Clone)]
pub struct Lesion {
    pub severity: Severity,
    pub code: String,
    pub span: Span,
    pub message: String,
    pub cause: Option<String>,
    pub reckoning: Vec<Span>,
    pub prognosis: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_map::FileId;

    fn span(start: u32, end: u32) -> Span {
        Span {
            file: FileId(0),
            start,
            end,
        }
    }

    #[test]
    fn join_covers_both_spans() {
        assert_eq!(span(4, 9).join(span(2, 5)), span(2, 9));
        assert_eq!(span(2, 5).join(span(4, 9)), span(2, 9));
        assert_eq!(span(0, 1).join(span(0, 1)), span(0, 1));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "cannot join spans from different files")]
    fn join_rejects_foreign_files_in_debug_builds() {
        let a = Span {
            file: FileId(0),
            start: 0,
            end: 1,
        };
        let b = Span {
            file: FileId(1),
            start: 0,
            end: 1,
        };
        let _ = a.join(b);
    }
}
