//! Staged semantic checking shared by the driver and compiler tools.

#![deny(unsafe_code)]

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_resolve::{query::Database, Module};

/// Diagnostics and coverage for a project check.
#[derive(Debug, Default)]
pub struct Report {
    pub lesions: Vec<Lesion>,
    pub deferred_types: Vec<Span>,
    pub deferred_ownership: Vec<Span>,
}

impl Report {
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.lesions
            .iter()
            .any(|lesion| lesion.severity == Severity::Error)
    }
}

/// Run parsing, resolution, inference, and ownership checking. Stop after
/// the first stage with errors to avoid diagnosing dependent constructs twice.
#[must_use]
pub fn check(db: &mut Database, modules: &[Module]) -> Report {
    let mut syntax = Report::default();
    for module in modules {
        if let Some(parsed) = db.parse(module.file) {
            syntax.lesions.extend(parsed.lesions.iter().cloned());
        }
    }
    if syntax.has_errors() {
        sort_lesions(&mut syntax.lesions);
        return syntax;
    }

    let resolved = db.resolve(modules);
    let mut report = Report {
        lesions: resolved.lesions.clone(),
        ..Report::default()
    };
    if !report.has_errors() {
        let types = necrosis_infer::infer(&resolved);
        let ownership = necrosis_borrow::check(&resolved, &types);
        report.lesions.extend(types.lesions);
        report.lesions.extend(ownership.lesions);
        report.deferred_types = types.deferred;
        report.deferred_ownership = ownership.deferred;
    }
    sort_lesions(&mut report.lesions);
    report
}

fn sort_lesions(lesions: &mut Vec<Lesion>) {
    fn order(lesion: &Lesion) -> (u32, u32, u32, &str, &str, u8) {
        let severity = match lesion.severity {
            Severity::Error => 0,
            Severity::Warning => 1,
            Severity::Note => 2,
        };
        (
            lesion.span.file.0,
            lesion.span.start,
            lesion.span.end,
            &lesion.code,
            &lesion.message,
            severity,
        )
    }
    lesions.sort_by(|left, right| order(left).cmp(&order(right)));
    lesions.dedup_by(|left, right| order(left) == order(right));
}
