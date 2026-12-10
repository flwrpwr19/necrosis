use std::collections::HashMap;

use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use necrosis_layout::{FontId, Glyph, Paint, Point, Size};

/// A single face preference, size, and line height for a block of text.
/// Measurements are in logical pixels. Color uses straight-alpha sRGB.
#[derive(Debug, Clone, Copy)]
pub struct TextStyle<'a> {
    pub family: &'a str,
    pub font_size: f32,
    pub line_height: f32,
    pub color: [u8; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShapedText {
    /// Largest line advance and total line height, independent of paint origin.
    pub size: Size,
    /// Positioned glyph runs. Font slots belong to the originating text system.
    pub paint: Vec<Paint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    InvalidGeometry,
    NoUsableFont,
}

impl std::fmt::Display for TextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidGeometry => "invalid text metrics, origin, or wrap width",
            Self::NoUsableFont => "no usable face in the text system",
        })
    }
}

impl std::error::Error for TextError {}

/// Discovers fonts and converts shaped text to layout paint commands.
pub struct TextSystem {
    fonts: FontSystem,
    has_usable_face: bool,
    slots: HashMap<fontdb::ID, FontId>,
}

impl TextSystem {
    /// Load the host font database. Share the result across text measurements.
    #[must_use]
    pub fn with_system_fonts() -> Self {
        Self::new(FontSystem::new())
    }

    /// Use only the supplied font files and a BCP 47 locale for fallback.
    #[must_use]
    pub fn from_fonts(locale: &str, fonts: impl IntoIterator<Item = Vec<u8>>) -> Self {
        let mut db = fontdb::Database::new();
        for data in fonts {
            db.load_font_data(data);
        }
        Self::new(FontSystem::new_with_locale_and_db(locale.into(), db))
    }

    fn new(mut fonts: FontSystem) -> Self {
        let attrs = Attrs::new();
        let candidates: Vec<_> = fonts
            .db()
            .faces()
            .filter(|face| attrs.matches(face))
            .map(|face| face.id)
            .collect();
        let has_usable_face = candidates
            .into_iter()
            .any(|id| fonts.get_font(id).is_some());
        Self {
            fonts,
            has_usable_face,
            slots: HashMap::new(),
        }
    }

    /// Shape text at a viewport-space origin, wrapping to the optional logical width.
    ///
    /// # Errors
    ///
    /// Returns an error if the geometry is invalid or the font database cannot
    /// shape nonempty text.
    pub fn shape(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        origin: Point,
        wrap_width: Option<f32>,
    ) -> Result<ShapedText, TextError> {
        if !style.font_size.is_finite()
            || style.font_size <= 0.0
            || !style.line_height.is_finite()
            || style.line_height <= 0.0
            || !origin.x.is_finite()
            || !origin.y.is_finite()
            || wrap_width.is_some_and(|width| !width.is_finite() || width < 0.0)
        {
            return Err(TextError::InvalidGeometry);
        }

        let mut shaped = ShapedText {
            size: Size {
                width: 0.0,
                height: style.line_height,
            },
            paint: Vec::new(),
        };
        if text.is_empty() {
            return Ok(shaped);
        }
        if !self.has_usable_face {
            return Err(TextError::NoUsableFont);
        }

        let metrics = Metrics::new(style.font_size, style.line_height);
        let attrs = Attrs::new().family(Family::Name(style.family));
        let mut buffer = Buffer::new_empty(metrics);
        buffer.set_size(&mut self.fonts, wrap_width, None);
        buffer.set_text(&mut self.fonts, text, attrs, Shaping::Advanced);
        for run in buffer.layout_runs() {
            shaped.size.width = shaped.size.width.max(run.line_w);
            shaped.size.height = run.line_top + run.line_height;
            for glyph in run.glyphs {
                let font = self.font_slot(glyph.font_id);
                let positioned = Glyph {
                    index: u32::from(glyph.glyph_id),
                    baseline: Point {
                        x: origin.x + glyph.x + glyph.font_size * glyph.x_offset,
                        y: origin.y + run.line_y + glyph.y - glyph.font_size * glyph.y_offset,
                    },
                };
                match shaped.paint.last_mut() {
                    Some(Paint::GlyphRun {
                        font: prior,
                        glyphs,
                        ..
                    }) if *prior == font => {
                        glyphs.push(positioned);
                    }
                    _ => shaped.paint.push(Paint::GlyphRun {
                        font,
                        font_size: style.font_size,
                        color: style.color,
                        glyphs: vec![positioned],
                    }),
                }
            }
        }
        // cosmic-text's line iterator stops at the final line terminator.
        if text.ends_with(['\r', '\n']) {
            shaped.size.height += style.line_height;
        }
        Ok(shaped)
    }

    fn font_slot(&mut self, id: fontdb::ID) -> FontId {
        let next_slot = u32::try_from(self.slots.len()).expect("fontdb face count fits u32");
        *self.slots.entry(id).or_insert(FontId(next_slot))
    }
}
