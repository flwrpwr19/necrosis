use necrosis_layout::{Glyph, Paint, Point};
use necrosis_ui_gpu::{TextError, TextStyle, TextSystem};

const FONT: &[u8] = include_bytes!("fonts/noto-sans-hebrew-subset.ttf");
const STYLE: TextStyle<'_> = TextStyle {
    family: "Noto Sans Hebrew",
    font_size: 16.0,
    line_height: 24.0,
    color: [12, 34, 56, 255],
};

#[test]
fn shapes_hebrew_in_visual_order() {
    let mut fonts = TextSystem::from_fonts("he", [FONT.to_vec()]);
    let mut glyphs = |input| {
        let layout = fonts.shape(input, STYLE, Point::default(), None).unwrap();
        let [Paint::GlyphRun { glyphs, .. }] = layout.paint.as_slice() else {
            panic!("expected one font run");
        };
        glyphs.clone()
    };

    let mut visual = glyphs("אבג");
    visual.sort_by(|left, right| left.baseline.x.total_cmp(&right.baseline.x));
    let ids: Vec<_> = visual.iter().map(|glyph| glyph.index).collect();
    let expected = ["ג", "ב", "א"].map(|letter| glyphs(letter)[0].index);
    assert_eq!(ids, expected);
    assert!(ids.iter().all(|id| *id != 0));
    assert!(visual
        .windows(2)
        .all(|pair| pair[0].baseline.x < pair[1].baseline.x));
}

#[test]
fn measures_the_trailing_empty_line_and_handles_missing_fonts() {
    let mut fonts = TextSystem::from_fonts("en", [FONT.to_vec()]);
    let layout = fonts
        .shape("abc\r\n", STYLE, Point::default(), None)
        .unwrap();
    assert!((layout.size.height - 48.0).abs() < 0.001);

    let mut empty = TextSystem::from_fonts("en", []);
    assert_eq!(
        empty.shape("abc", STYLE, Point::default(), None),
        Err(TextError::NoUsableFont)
    );
    let layout = empty.shape("", STYLE, Point::default(), None).unwrap();
    assert!(layout.paint.is_empty());
    assert!((layout.size.height - 24.0).abs() < 0.001);
}

#[test]
fn shapes_and_measures_latin_with_wrapping_and_origin() {
    let mut fonts = TextSystem::from_fonts("en", [FONT.to_vec()]);
    let origin = Point { x: 5.0, y: 10.0 };
    let natural = fonts.shape("abc abc", STYLE, origin, None).unwrap();
    let word = fonts.shape("abc", STYLE, origin, None).unwrap();
    let wrapped = fonts
        .shape("abc abc", STYLE, origin, Some(word.size.width + 0.5))
        .unwrap();
    assert!(natural.size.width > wrapped.size.width);
    assert!((wrapped.size.height - 48.0).abs() < 0.001);

    let glyphs: Vec<&Glyph> = wrapped
        .paint
        .iter()
        .flat_map(|command| {
            let Paint::GlyphRun { color, glyphs, .. } = command else {
                panic!("expected a glyph run");
            };
            assert_eq!(*color, STYLE.color);
            glyphs
        })
        .collect();
    assert!(glyphs.iter().all(|glyph| glyph.index != 0));
    assert!((glyphs[0].baseline.x - origin.x).abs() < 0.001);
    assert!(glyphs[0].baseline.y > origin.y);
    assert!((glyphs.last().unwrap().baseline.y - glyphs[0].baseline.y - 24.0).abs() < 0.001);

    assert!(fonts.shape("abc", STYLE, origin, Some(f32::NAN)).is_err());
    assert!(fonts
        .shape(
            "abc",
            TextStyle {
                line_height: 0.0,
                ..STYLE
            },
            origin,
            None
        )
        .is_err());
}

#[test]
fn rasterizes_positioned_glyphs_at_device_scale_and_reuses_bitmaps() {
    use std::sync::Arc;

    let mut fonts = TextSystem::from_fonts("en", [FONT.to_vec()]);
    let shaped = fonts.shape("A A", STYLE, Point::default(), None).unwrap();
    let [Paint::GlyphRun {
        font,
        font_size,
        glyphs,
        ..
    }] = shaped.paint.as_slice()
    else {
        panic!("expected one font run");
    };
    let glyph = glyphs[0];
    let image = fonts
        .rasterize(*font, *font_size, glyph, 1.0)
        .unwrap()
        .unwrap();
    assert!(image.bitmap.pixels.iter().any(|&pixel| pixel > 0));
    assert_eq!(
        image.bitmap.pixels.len(),
        usize::try_from(image.bitmap.width * image.bitmap.height).unwrap()
    );

    let mut moved = glyph;
    moved.baseline.x += 40.0;
    let translation = fonts
        .rasterize(*font, *font_size, moved, 1.0)
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(&image.bitmap, &translation.bitmap));
    assert_eq!(translation.origin, [image.origin[0] + 40, image.origin[1]]);

    let doubled = fonts
        .rasterize(*font, *font_size, glyph, 2.0)
        .unwrap()
        .unwrap();
    assert!(doubled.bitmap.height > image.bitmap.height);
    assert!(fonts
        .rasterize(*font, *font_size, glyphs[1], 1.0)
        .unwrap()
        .is_none());
    assert!(fonts.rasterize(*font, *font_size, glyph, f32::NAN).is_err());
    assert!(fonts
        .rasterize(necrosis_layout::FontId(u32::MAX), *font_size, glyph, 1.0)
        .is_err());
}
