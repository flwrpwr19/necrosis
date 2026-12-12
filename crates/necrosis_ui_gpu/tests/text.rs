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

#[test]
fn shapes_a_checked_typography_token_with_appearance_overrides() {
    use necrosis_diags::FileId;
    use necrosis_resolve::{query::Database, Module};
    use necrosis_syntax::{SurfaceItem, TomeItem};

    let mut db = Database::default();
    let app = FileId(0);
    let theme = FileId(1);
    db.set_source(
        app,
        r#"graft theme; surface View { Text("AB") style type.body }"#,
    );
    db.set_source(
        theme,
        r#"expose token type.body: text_style = {
            font: "Necrosis Color Fixture", size: 20px, weight: 400, leading: 1.5
        } { dark = { size: 30px, leading: 2 }; }"#,
    );
    let program = necrosis_check::analyze(
        &mut db,
        &[Module::new(app, ["app"]), Module::new(theme, ["theme"])],
    )
    .unwrap();
    let TomeItem::Surface(surface) = &program.resolved.tomes[0].1.tome.items[1].node else {
        panic!("expected a surface");
    };
    let SurfaceItem::Element(element) = &surface.body.items[0].node else {
        panic!("expected a widget");
    };
    let token = program.inferred.element_style(element.span).unwrap();
    let color_font = include_bytes!("fonts/necrosis-color-fixture.ttf");
    let mut fonts = TextSystem::from_fonts("en", [FONT.to_vec(), color_font.to_vec()]);
    let light = fonts
        .shape_with_token("AB", token, None, STYLE, Point::default(), None)
        .unwrap();
    let dark = fonts
        .shape_with_token("AB", token, Some("dark"), STYLE, Point::default(), None)
        .unwrap();
    assert!((light.size.height - 30.0).abs() < 0.001);
    assert!((dark.size.height - 60.0).abs() < 0.001);
    assert!(dark.size.width > light.size.width);
    let [Paint::GlyphRun {
        font,
        font_size,
        glyphs,
        color,
    }] = dark.paint.as_slice()
    else {
        panic!("expected a single glyph run");
    };
    assert_eq!(*color, STYLE.color);
    assert!((*font_size - 30.0).abs() < 0.001);
    let image = fonts
        .rasterize(*font, *font_size, glyphs[1], 1.0)
        .unwrap()
        .unwrap();
    assert_eq!(image.bitmap.format, necrosis_ui_gpu::GlyphFormat::Color);
}

fn raster_input() -> (TextSystem, necrosis_layout::FontId, Glyph) {
    let mut fonts = TextSystem::from_fonts("en", [FONT.to_vec()]);
    let shaped = fonts.shape("A", STYLE, Point::default(), None).unwrap();
    let [Paint::GlyphRun { font, glyphs, .. }] = shaped.paint.as_slice() else {
        panic!("expected a single glyph run");
    };
    (fonts, *font, glyphs[0])
}

macro_rules! invalid_raster_geometry {
    ($($name:ident => $size:literal, $scale:expr, $origin:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let (mut fonts, font, mut glyph) = raster_input();
                glyph.baseline = $origin;
                assert!(matches!(
                    fonts.rasterize(font, $size, glyph, $scale),
                    Err(TextError::InvalidGeometry),
                ));
            }
        )*
    }
}

invalid_raster_geometry! {
    raster_rejects_negative_device_scale => 16.0, -1.0, Point::default();
    raster_rejects_a_device_scaled_size_above_the_limit => 1025.0, 2.0, Point::default();
    raster_rejects_an_infinite_vertical_position => 16.0, 1.0, Point { x: 0.0, y: f32::INFINITY };
    raster_rejects_a_position_outside_the_device_coordinate_range => 16.0, 2.0, Point { x: 2_147_483_648.0, y: 0.0 };
}

#[test]
fn raster_rejects_an_index_outside_the_font_glyph_range() {
    let (mut fonts, font, mut glyph) = raster_input();
    glyph.index = u32::from(u16::MAX) + 1;
    assert!(matches!(
        fonts.rasterize(font, STYLE.font_size, glyph, 1.0),
        Err(TextError::InvalidGlyph),
    ));
}
