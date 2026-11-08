//! Source-file storage and byte-offset to line/column mapping.

/// Identifies one file within a [`SourceMap`]; ids start at 0 and increment
/// in the order files are added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileId(pub u32);

/// A half-open byte range `[start, end)` within a single source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub file: FileId,
    /// Byte offset of the first character covered.
    pub start: u32,
    /// Byte offset one past the last character covered.
    pub end: u32,
}

impl Span {
    /// Returns the smallest span covering both `self` and `other`.
    ///
    /// Both spans must belong to the same file; joining across files is a
    /// programming error and trips a `debug_assert`.
    #[must_use]
    pub fn join(self, other: Span) -> Span {
        debug_assert_eq!(
            self.file, other.file,
            "cannot join spans from different files"
        );
        Span {
            file: self.file,
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

/// Every source file the compiler has read, plus the index that turns byte
/// offsets into 1-based `(line, column)` positions.
#[derive(Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
}

struct SourceFile {
    name: String,
    text: String,
    /// Byte offset at which each line starts; always begins with `0`.
    line_starts: Vec<u32>,
}

impl SourceMap {
    /// Creates an empty map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores `text` under `name` and returns its fresh [`FileId`].
    ///
    /// Lines are terminated by `'\n'`; a `'\r'` immediately before it is
    /// treated as part of the terminator.
    pub fn add_file(&mut self, name: &str, text: &str) -> FileId {
        let id = to_u32(self.files.len());
        let mut line_starts = vec![0];
        for (offset, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(to_u32(offset + 1));
            }
        }
        self.files.push(SourceFile {
            name: name.to_owned(),
            text: text.to_owned(),
            line_starts,
        });
        FileId(id)
    }

    /// The name `add_file` was given for this file.
    ///
    /// # Panics
    ///
    /// Panics if `file` was not returned by this map's `add_file`.
    #[must_use]
    pub fn name(&self, file: FileId) -> &str {
        &self.source(file).name
    }

    /// The full text of this file.
    ///
    /// # Panics
    ///
    /// Panics if `file` was not returned by this map's `add_file`.
    #[must_use]
    pub fn text(&self, file: FileId) -> &str {
        &self.source(file).text
    }

    /// The 1-based `(line, column)` of a byte offset.
    ///
    /// The column counts characters, not bytes, so renderer carets line up
    /// under multi-byte glyphs. Offsets past the end of the file clamp to
    /// its last position.
    ///
    /// # Panics
    ///
    /// Panics if `file` was not returned by this map's `add_file`, or if
    /// `offset` falls inside a multi-byte character.
    #[must_use]
    pub fn line_col(&self, file: FileId, offset: u32) -> (u32, u32) {
        let source = self.source(file);
        let line = source.line_starts.partition_point(|&start| start <= offset);
        let line_start = source.line_starts[line - 1];
        let end = to_u32(source.text.len());
        let col = source.text[line_start as usize..(offset.min(end)) as usize]
            .chars()
            .count()
            + 1;
        (to_u32(line), to_u32(col))
    }

    /// The content of `line` (1-based) without its terminator.
    ///
    /// Returns an empty string for out-of-range lines.
    ///
    /// # Panics
    ///
    /// Panics if `file` was not returned by this map's `add_file`.
    #[must_use]
    pub fn line_text(&self, file: FileId, line: u32) -> &str {
        if line == 0 {
            return "";
        }
        let source = self.source(file);
        let idx = (line - 1) as usize;
        let start = match source.line_starts.get(idx) {
            Some(&start) => start as usize,
            None => return "",
        };
        let end = match source.line_starts.get(idx + 1) {
            Some(&next) => next as usize,
            None => source.text.len(),
        };
        source.text[start..end]
            .trim_end_matches('\n')
            .trim_end_matches('\r')
    }

    fn source(&self, file: FileId) -> &SourceFile {
        &self.files[file.0 as usize]
    }
}

/// Narrows an internal `usize` for the `u32`-based public interfaces.
fn to_u32(n: usize) -> u32 {
    u32::try_from(n).expect("source files and line counts fit in u32")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_file_assigns_sequential_ids() {
        let mut sm = SourceMap::new();
        assert_eq!(sm.add_file("a.nc", ""), FileId(0));
        assert_eq!(sm.add_file("b.nc", ""), FileId(1));
        assert_eq!(sm.add_file("c.nc", ""), FileId(2));
    }

    #[test]
    fn name_and_text_round_trip() {
        let mut sm = SourceMap::new();
        let id = sm.add_file("src/main.nc", "vessel x: int = 1;\n");
        assert_eq!(sm.name(id), "src/main.nc");
        assert_eq!(sm.text(id), "vessel x: int = 1;\n");
    }

    #[test]
    fn line_col_is_one_based() {
        let mut sm = SourceMap::new();
        let id = sm.add_file("a.nc", "ab\ncd");
        assert_eq!(sm.line_col(id, 0), (1, 1));
        assert_eq!(sm.line_col(id, 1), (1, 2));
        assert_eq!(sm.line_col(id, 2), (1, 3)); // the '\n' itself
        assert_eq!(sm.line_col(id, 3), (2, 1));
        assert_eq!(sm.line_col(id, 5), (2, 3));
    }

    #[test]
    fn line_col_counts_characters_not_bytes() {
        let mut sm = SourceMap::new();
        let id = sm.add_file("a.nc", "let \u{1f525} = 1;\n");
        // The `1` sits at byte 11 but character 9 of line 1.
        assert_eq!(sm.line_col(id, 11), (1, 9));
    }

    #[test]
    fn line_col_clamps_offsets_past_end_of_file() {
        let mut sm = SourceMap::new();
        let id = sm.add_file("a.nc", "ab");
        assert_eq!(sm.line_col(id, 900), (1, 3));
    }

    #[test]
    fn line_text_excludes_terminators() {
        let mut sm = SourceMap::new();
        let id = sm.add_file("a.nc", "one\ntwo\r\nthree");
        assert_eq!(sm.line_text(id, 1), "one");
        assert_eq!(sm.line_text(id, 2), "two");
        assert_eq!(sm.line_text(id, 3), "three");
        assert_eq!(sm.line_text(id, 0), "");
        assert_eq!(sm.line_text(id, 4), "");
    }

    #[test]
    fn empty_file_has_one_empty_line() {
        let mut sm = SourceMap::new();
        let id = sm.add_file("a.nc", "");
        assert_eq!(sm.line_col(id, 0), (1, 1));
        assert_eq!(sm.line_text(id, 1), "");
        assert_eq!(sm.line_text(id, 2), "");
    }
}
