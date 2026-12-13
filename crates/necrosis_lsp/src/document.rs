use necrosis_diags::{FileId, Lesion, Severity, Span};
use std::sync::Arc;

use necrosis_resolve::query::{Database, Symbol, SymbolKind};
use serde_json::{json, Value};

pub(super) struct Document {
    pub(super) version: i64,
    pub(super) text: String,
    symbols: Option<Arc<[Symbol]>>,
    lines: Vec<usize>,
}

impl Document {
    pub(super) fn new(version: i64, text: &str) -> Self {
        let mut document = Self {
            version,
            text: String::new(),
            symbols: None,
            lines: Vec::new(),
        };
        document.replace(version, text);
        document
    }

    pub(super) fn replace(&mut self, version: i64, text: &str) {
        self.version = version;
        self.symbols = None;
        self.text.clear();
        self.text.push_str(text);
        index_lines(text, &mut self.lines);
    }

    pub(super) fn diagnostics(&self, file: FileId, lesions: Vec<Lesion>, uri: &str) -> Vec<Value> {
        lesions
            .into_iter()
            .filter(|lesion| lesion.span.file == file)
            .map(|lesion| {
                let severity = match lesion.severity {
                    Severity::Error => 1,
                    Severity::Warning => 2,
                    Severity::Note => 3,
                };
                let mut message = lesion.message;
                for note in [lesion.cause, lesion.prognosis].into_iter().flatten() {
                    message.push('\n');
                    message.push_str(&note);
                }
                let related: Vec<_> = lesion
                    .reckoning
                    .into_iter()
                    .filter(|span| span.file == file)
                    .map(|span| {
                        json!({
                            "location": {"uri": uri, "range": self.range(span)},
                            "message": "Related source"
                        })
                    })
                    .collect();
                let mut diagnostic = json!({
                    "range": self.range(lesion.span),
                    "severity": severity, "code": lesion.code,
                    "source": "necrosis", "message": message
                });
                if !related.is_empty() {
                    diagnostic["relatedInformation"] = json!(related);
                }
                diagnostic
            })
            .collect()
    }

    pub(super) fn symbols(&mut self) -> Vec<Value> {
        if self.symbols.is_none() {
            let mut db = Database::default();
            let file = FileId(0);
            db.set_source(file, &self.text);
            self.symbols = db.symbols(file);
        }
        self.symbols
            .iter()
            .flat_map(|symbols| symbols.iter())
            .map(|symbol| {
                let kind = match symbol.kind {
                    SymbolKind::Rite | SymbolKind::Culture => 12,
                    SymbolKind::Tissue => 23,
                    SymbolKind::Enum => 10,
                    SymbolKind::TypeAlias | SymbolKind::Surface => 5,
                    SymbolKind::Graft => 11,
                    SymbolKind::Fossil | SymbolKind::Token => 14,
                    SymbolKind::Vessel => 13,
                };
                let range = self.range(symbol.span);
                json!({
                    "name": symbol.name, "kind": kind,
                    "range": range, "selectionRange": range
                })
            })
            .collect()
    }

    pub(super) fn format(&self) -> Vec<Value> {
        match necrosis_fmt::format_source(&self.text) {
            Ok(new_text) if new_text != self.text => vec![json!({
                "range": {"start": self.position(0), "end": self.position(self.text.len())},
                "newText": new_text
            })],
            _ => Vec::new(),
        }
    }

    pub(super) fn offset(&self, line: usize, character: usize) -> Option<u32> {
        let start = *self.lines.get(line)?;
        let end = self.lines.get(line + 1).copied().unwrap_or(self.text.len());
        let contents = self.text[start..end].trim_end_matches(['\r', '\n']);
        let mut units = 0;
        for (byte, ch) in contents.char_indices() {
            if units == character {
                return u32::try_from(start + byte).ok();
            }
            units += ch.len_utf16();
        }
        (units == character)
            .then(|| u32::try_from(start + contents.len()).ok())
            .flatten()
    }

    fn range(&self, span: Span) -> Value {
        json!({
            "start": self.position(span.start as usize),
            "end": self.position(span.end as usize)
        })
    }

    fn position(&self, offset: usize) -> Value {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        indexed_position(&self.text, &self.lines, offset)
            .expect("document offset is a character boundary")
    }
}

pub(super) fn index_lines(text: &str, lines: &mut Vec<usize>) {
    lines.clear();
    lines.push(0);
    lines.extend(
        text.bytes()
            .enumerate()
            .filter_map(|(offset, byte)| (byte == b'\n').then_some(offset + 1)),
    );
}

fn indexed_position(text: &str, lines: &[usize], offset: usize) -> Option<Value> {
    let line = lines.partition_point(|&start| start <= offset) - 1;
    let contents = text.get(lines[line]..offset)?;
    Some(position(line, contents))
}

fn position(line: usize, prefix: &str) -> Value {
    let column = prefix
        .strip_suffix('\r')
        .unwrap_or(prefix)
        .encode_utf16()
        .count();
    json!({"line":line,"character":column})
}

pub(super) fn indexed_range(text: &str, lines: &[usize], span: Span) -> Option<Value> {
    Some(json!({
        "start":indexed_position(text, lines, span.start as usize)?,
        "end":indexed_position(text, lines, span.end as usize)?
    }))
}

/// Translate a compiler span without retaining another copy of a closed file.
pub(super) fn location_range(text: &str, span: Span) -> Option<Value> {
    let position = |offset: u32| {
        let prefix = text.get(..offset as usize)?;
        let line = prefix.bytes().filter(|&byte| byte == b'\n').count();
        let last = prefix.rsplit('\n').next().unwrap_or_default();
        Some(position(line, last))
    };
    Some(json!({"start":position(span.start)?,"end":position(span.end)?}))
}
