//! Golden tests for the colorless pathology-report format (spec §7.3).
//!
//! Every expected string is byte-exact. The renderer must never emit ANSI
//! color codes when `Renderer::color` is `false`.

use necrosis_diags::{Lesion, Renderer, Severity, SourceMap, Span};

/// Narrows a test offset to the `u32` the interfaces use.
fn offset(n: usize) -> u32 {
    u32::try_from(n).expect("test offsets fit in u32")
}

/// A bare lesion; tests override `cause`/`reckoning`/`prognosis` as needed.
fn lesion(severity: Severity, code: &str, span: Span, message: &str) -> Lesion {
    Lesion {
        severity,
        code: code.to_owned(),
        span,
        message: message.to_owned(),
        cause: None,
        reckoning: Vec::new(),
        prognosis: None,
    }
}

#[test]
fn renders_pathology_format() {
    let mut sm = SourceMap::new();
    let main = sm.add_file("src/main.nc", "a\nb\nvessel x: int = ;\n");
    let lib = sm.add_file("src/lib.nc", "0\n1\n2\n3\n4\n5\n6\n7\n8\n");
    let semi = sm.text(main).find(';').expect("test source has a `;`");
    let semi_span = Span {
        file: main,
        start: offset(semi),
        end: offset(semi) + 1,
    };

    let report_lesion = Lesion {
        cause: Some("the vessel initializer is missing".to_owned()),
        reckoning: vec![
            semi_span,
            // byte 16 is the start of line 9 of lib
            Span {
                file: lib,
                start: offset(16),
                end: offset(17),
            },
        ],
        prognosis: Some("add an expression after `=`".to_owned()),
        ..lesion(
            Severity::Error,
            "E010",
            semi_span,
            "unexpected token `;`, expected an expression",
        )
    };

    let report = Renderer { color: false }.render(&sm, &[report_lesion]);

    // The brief's example header reads `src/main.nc:3:9`, but its own caret
    // sits under the `;` — character 17 of `vessel x: int = ;` — and both
    // the header column and the caret derive from `span.start` (brief rule:
    // "caret under `start`"). `3:17` is the only self-consistent reading;
    // see the task report for the full analysis.
    assert_eq!(
        report,
        concat!(
            "ERROR [lesion: src/main.nc:3:17: E010]\n",
            "  unexpected token `;`, expected an expression\n",
            "  cause: the vessel initializer is missing\n",
            "  prognosis: add an expression after `=`\n",
            "\n",
            "    3 | vessel x: int = ;\n",
            "      |                 ^\n",
            "\n",
            "  reckoning:\n",
            "    src/main.nc:3 → src/lib.nc:9",
        )
    );
}

#[test]
fn multiline_caret() {
    let mut sm = SourceMap::new();
    let text = "vessel f: int = 🔥;\n";
    let file = sm.add_file("src/wide.nc", text);
    let glyph = text
        .find('\u{1f525}')
        .expect("test source has a wide glyph");

    // The span covers the whole `🔥` (4 bytes, 1 character): exactly one
    // caret must be rendered, aligned under it.
    let span = Span {
        file,
        start: offset(glyph),
        end: offset(glyph + '\u{1f525}'.len_utf8()),
    };
    let report = Renderer { color: false }.render(
        &sm,
        &[lesion(
            Severity::Warning,
            "W8001",
            span,
            "unwise glyph in vessel initializer",
        )],
    );

    assert_eq!(
        report,
        concat!(
            "Warning [lesion: src/wide.nc:1:17: W8001]\n",
            "  unwise glyph in vessel initializer\n",
            "\n",
            "    1 | vessel f: int = 🔥;\n",
            "      |                 ^",
        )
    );
}

#[test]
fn reckoning_stack_order() {
    let mut sm = SourceMap::new();
    let rite = sm.add_file("src/rite.nc", "rite greet\nvessel x: int = ;\n");
    let tome = sm.add_file("src/tome.nc", "a\nb\nc\nd\ne\n");
    let semi = sm.text(rite).find(';').expect("test source has a `;`");
    let x = sm.text(rite).find('x').expect("test source has an `x`");
    let semi_span = Span {
        file: rite,
        start: offset(semi),
        end: offset(semi) + 1,
    };

    // Reckoning frames deliberately not in file or line order: the vec's
    // order must be preserved verbatim.
    let first = Lesion {
        reckoning: vec![
            // byte 8 is the start of line 5 of tome
            Span {
                file: tome,
                start: offset(8),
                end: offset(9),
            },
            semi_span,
        ],
        ..lesion(Severity::Error, "E001", semi_span, "expected an expression")
    };
    // Empty reckoning: no reckoning section and no trailing blank line.
    let second = lesion(
        Severity::Warning,
        "W8001",
        Span {
            file: rite,
            start: offset(x),
            end: offset(x) + 1,
        },
        "vessel `x` is never read",
    );

    let report = Renderer { color: false }.render(&sm, &[first, second]);

    assert_eq!(
        report,
        concat!(
            "ERROR [lesion: src/rite.nc:2:17: E001]\n",
            "  expected an expression\n",
            "\n",
            "    2 | vessel x: int = ;\n",
            "      |                 ^\n",
            "\n",
            "  reckoning:\n",
            "    src/tome.nc:5 → src/rite.nc:2\n",
            "\n",
            "Warning [lesion: src/rite.nc:2:8: W8001]\n",
            "  vessel `x` is never read\n",
            "\n",
            "    2 | vessel x: int = ;\n",
            "      |        ^",
        )
    );
}

#[test]
fn borrow_region_reckoning_shows_both_lines_of_multiline_origin() {
    let mut sm = SourceMap::new();
    let file = sm.add_file("src/regions.nc", "vessel p =\n    &source;\nreturn p;\n");
    let text = sm.text(file);
    let return_start = offset(text.find("return").unwrap());
    let report = Renderer { color: false }.render(
        &sm,
        &[Lesion {
            reckoning: vec![Span {
                file,
                start: 0,
                end: return_start,
            }],
            ..lesion(
                Severity::Error,
                "E306",
                Span {
                    file,
                    start: return_start,
                    end: return_start + 9,
                },
                "reference outlives its lender",
            )
        }],
    );
    assert!(report.contains("src/regions.nc:1–2"), "{report}");
}
