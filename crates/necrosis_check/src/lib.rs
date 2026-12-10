//! Staged semantic checking shared by the driver and compiler tools.

#![deny(unsafe_code)]

use std::sync::Arc;

use necrosis_diags::{FileId, Lesion, Severity, Span};
use necrosis_infer::Inferred;
use necrosis_resolve::{query::Database, Module, Resolved};

/// Diagnostics and coverage for a project check.
#[derive(Debug, Default)]
pub struct Report {
    pub lesions: Vec<Lesion>,
    /// Requested file IDs with no source in the database.
    pub missing_sources: Vec<FileId>,
    pub deferred_types: Vec<Span>,
    pub deferred_ownership: Vec<Span>,
}

impl Report {
    #[must_use]
    pub fn has_errors(&self) -> bool {
        !self.missing_sources.is_empty()
            || self
                .lesions
                .iter()
                .any(|lesion| lesion.severity == Severity::Error)
    }
}

/// Checked source with its typed expressions and coverage report.
#[derive(Debug)]
pub struct Analysis {
    pub resolved: Arc<Resolved>,
    pub inferred: Inferred,
    pub report: Report,
}

/// One analyzed program with complete type and ownership coverage.
#[derive(Debug)]
pub struct VerifiedProgram(Analysis);

impl VerifiedProgram {
    #[must_use]
    pub fn resolved(&self) -> &Resolved {
        &self.0.resolved
    }

    #[must_use]
    pub fn inferred(&self) -> &Inferred {
        &self.0.inferred
    }

    #[must_use]
    pub fn report(&self) -> &Report {
        &self.0.report
    }
}

/// Run parsing, resolution, inference, and ownership checking. Stop after
/// the first stage with errors to avoid diagnosing dependent constructs twice.
#[must_use]
pub fn check(db: &mut Database, modules: &[Module]) -> Report {
    match analyze(db, modules) {
        Ok(program) => program.report,
        Err(report) => report,
    }
}

/// Check a loaded project and retain its semantic inputs for later compiler stages.
///
/// # Errors
///
/// Returns the semantic report if a source is missing or any stage reports
/// an error or defers work.
pub fn verify(db: &mut Database, modules: &[Module]) -> Result<VerifiedProgram, Report> {
    let analysis = analyze(db, modules)?;
    if !analysis.report.deferred_types.is_empty() || !analysis.report.deferred_ownership.is_empty()
    {
        return Err(analysis.report);
    }
    Ok(VerifiedProgram(analysis))
}

/// Check a project and retain its resolved and typed inputs, including partial coverage.
///
/// # Errors
///
/// Returns the semantic report if a source is missing or a stage reports an error.
pub fn analyze(db: &mut Database, modules: &[Module]) -> Result<Analysis, Report> {
    let mut syntax = Report::default();
    for module in modules {
        if let Some(parsed) = db.parse(module.file) {
            syntax.lesions.extend(parsed.lesions.iter().cloned());
        } else {
            syntax.missing_sources.push(module.file);
        }
    }
    if syntax.has_errors() {
        sort_lesions(&mut syntax.lesions);
        return Err(syntax);
    }

    let resolved = db.resolve(modules);
    let mut report = Report {
        lesions: resolved.lesions.clone(),
        ..Report::default()
    };
    if report.has_errors() {
        sort_lesions(&mut report.lesions);
        return Err(report);
    }
    let inferred = necrosis_infer::infer(&resolved);
    let ownership = necrosis_borrow::check(&resolved, &inferred);
    report.lesions.extend(inferred.lesions.iter().cloned());
    report.lesions.extend(ownership.lesions);
    report.deferred_types.clone_from(&inferred.deferred);
    report.deferred_ownership = ownership.deferred;
    sort_lesions(&mut report.lesions);
    if report.has_errors() {
        return Err(report);
    }
    Ok(Analysis {
        resolved,
        inferred,
        report,
    })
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
