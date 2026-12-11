use necrosis_diags::{FileId, Severity};
use necrosis_resolve::{query::Database, Module};

fn findings(source: &str, strict: bool) -> Vec<(String, String)> {
    let mut database = Database::default();
    let file = FileId(0);
    database.set_source(file, source);
    let resolved = database.resolve(&[Module::new(file, ["design"])]);
    assert!(resolved.lesions.is_empty(), "{:?}", resolved.lesions);
    necrosis_lint::inspect(&resolved, strict)
        .into_iter()
        .map(|lesion| {
            assert_eq!(
                lesion.severity,
                if strict {
                    Severity::Error
                } else {
                    Severity::Warning
                }
            );
            (lesion.code, lesion.message)
        })
        .collect()
}

#[test]
fn diagnoses_contrast_token_literals_and_small_controls() {
    let found = findings(
        r#"
        token ink: color = #777777;
        token paper: color = #FFFFFF;
        token space.sm: length = 8px;
        surface View {
            color: token.ink;
            background: token.paper;
            Column(spacing: 8px) {
                Button("Save", width: 40px, height: 32px)
            }
        }
    "#,
        true,
    );
    assert_eq!(
        found,
        [
            (
                "W8001".into(),
                "contrast 4.48:1 < 4.5:1 for token.ink on token.paper".into()
            ),
            (
                "W8003".into(),
                "raw spacing value matches token.space.sm".into()
            ),
            (
                "W8004".into(),
                "Button hit target is 40px wide and 32px high (minimum 44px per side)".into()
            ),
        ]
    );
}

#[test]
fn accepts_large_text_token_spacing_and_explicitly_sized_controls() {
    assert!(findings(
        r#"
        token ink: color = #777777;
        token paper: color = #FFFFFF;
        token space.sm: length = 8px;
        token type.heading: text_style = { size: 24px, weight: 400 };
        surface View {
            Column(spacing: token.space.sm) {
                Text("Heading") style type.heading { color: token.ink; background: token.paper; }
                Button("Save", width: 44px, height: 44px)
            }
        }
    "#,
        false
    )
    .is_empty());
}

#[test]
fn checks_theme_variants_and_literal_size_overrides() {
    let found = findings(
        r#"
        token ink: color = #000000 { dark = #777777; }
        token paper: color = #FFFFFF { dark = #777777; }
        token space.tight: length = 24px;
        surface View {
            color: token.ink;
            background: token.paper;
            Input(label: "Name", width: 64px, height: 44px) {
                height: token.space.tight;
            }
        }
    "#,
        false,
    );
    assert_eq!(
        found,
        [
            (
                "W8001".into(),
                "contrast 1:1 < 4.5:1 for token.ink on token.paper (dark)".into()
            ),
            (
                "W8004".into(),
                "Input hit target is 24px high (minimum 44px per side)".into()
            ),
        ]
    );
}
