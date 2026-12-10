//! Pathology reporting for the Necrosis compiler.
//!
//! This crate owns the compiler's diagnostic vocabulary: a [`SourceMap`]
//! that stores every source file and maps byte offsets to 1-based
//! `(line, column)` positions (columns count characters, not bytes), the
//! [`Span`] and [`Lesion`] types that locate and describe a finding, and
//! the [`Renderer`] that turns lesions into the pathology-report format of
//! spec §7.3:
//!
//! ```text
//! ERROR [lesion: src/main.nc:3:17: E010]
//!   unexpected token `;`, expected an expression
//!
//!     3 | vessel x: int = ;
//!       |                 ^
//! ```
//!
//! The crate is a dependency leaf with no dependencies of its own, so it
//! stays embeddable in the LSP and the playground. Color is plain ANSI SGR
//! gated behind [`Renderer::color`]; golden output is always colorless.

#![deny(unsafe_code)]

mod lesion;
mod renderer;
mod source_map;

pub use lesion::{Lesion, Severity};
pub use renderer::Renderer;
pub use source_map::{FileId, SourceMap, Span};

/// Return the nearest candidate within two edits, breaking ties by name.
#[must_use]
pub fn nearby_name<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    candidates
        .filter_map(|candidate| {
            let distance = edit_distance(name, candidate);
            (distance <= 2).then_some((distance, candidate))
        })
        .min()
        .map(|(_, candidate)| candidate)
}

fn edit_distance(left: &str, right: &str) -> usize {
    let right: Vec<_> = right.chars().collect();
    let mut row: Vec<_> = (0..=right.len()).collect();
    for (i, first) in left.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &second) in right.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (row[j] + 1)
                .min(above + 1)
                .min(diagonal + usize::from(first != second));
            diagonal = above;
        }
    }
    row[right.len()]
}
