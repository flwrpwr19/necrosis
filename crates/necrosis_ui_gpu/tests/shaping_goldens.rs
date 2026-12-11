use std::{fmt::Write, path::Path};

use necrosis_layout::{Paint, Point};
use necrosis_ui_gpu::{GlyphFormat, TextStyle, TextSystem};

const FONTS: [&[u8]; 3] = [
    include_bytes!("fonts/noto-sans-hebrew-subset.ttf"),
    include_bytes!("fonts/noto-sans-cjk-jp-subset.otf"),
    include_bytes!("fonts/noto-color-emoji-subset.ttf"),
];
const STYLE: TextStyle<'_> = TextStyle {
    family: "Noto Sans Hebrew",
    font_size: 16.0,
    line_height: 24.0,
    color: [0, 0, 0, 255],
};

#[test]
fn latin_wraps_at_word_boundaries() {
    check("latin", "en", "AV type AV", Some(48.0));
}

#[test]
fn japanese_fallback_wraps_without_spaces() {
    check("cjk", "ja", "日本語かな。", Some(50.0));
}

#[test]
fn hebrew_reorders_around_latin_digits() {
    check("rtl", "he", "אבג 123 דה", Some(130.0));
}

#[test]
fn emoji_zwj_sequence_uses_one_color_glyph() {
    check("emoji", "en", "A👩‍💻😀B", None);
}

fn check(name: &str, locale: &str, text: &str, width: Option<f32>) {
    let mut fonts = TextSystem::from_fonts(locale, FONTS.map(<[u8]>::to_vec));
    let shaped = fonts.shape(text, STYLE, Point::default(), width).unwrap();
    let mut snapshot = format!(
        "{text}\nsize {:.2} × {:.2}\n",
        shaped.size.width, shaped.size.height
    );
    let mut color_glyphs = 0;
    for paint in shaped.paint {
        let Paint::GlyphRun {
            font,
            font_size,
            glyphs,
            ..
        } = paint
        else {
            panic!("shaping should emit glyph runs");
        };
        writeln!(snapshot, "font {}", font.0).unwrap();
        for glyph in glyphs {
            assert_ne!(glyph.index, 0, "{name} produced a missing glyph");
            writeln!(
                snapshot,
                "  {} @ {:.2}, {:.2}",
                glyph.index, glyph.baseline.x, glyph.baseline.y
            )
            .unwrap();
            if name == "emoji"
                && fonts
                    .rasterize(font, font_size, glyph, 1.0)
                    .unwrap()
                    .is_some_and(|image| image.bitmap.format == GlyphFormat::Color)
            {
                color_glyphs += 1;
            }
        }
    }
    if name == "emoji" {
        assert_eq!(color_glyphs, 2, "expected one color glyph per emoji");
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/text-goldens")
        .join(format!("{name}.txt"));
    if std::env::var_os("NECROSIS_UPDATE_TEXT_GOLDENS").is_some() {
        std::fs::write(&path, &snapshot).unwrap();
    } else {
        let expected = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(snapshot, expected, "{}", path.display());
    }
}
