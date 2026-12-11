use std::collections::HashMap;

use cosmic_text::{
    fontdb, Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, Weight,
};
use necrosis_layout::{FontId, Glyph, Paint, Point, Size};

use crate::raster::{RasterizedGlyph, Rasterizer};

/// A single face preference, size, and line height for a block of text.
/// Measurements are in logical pixels. Color uses straight-alpha sRGB.
#[derive(Debug, Clone, Copy)]
pub struct TextStyle<'a> {
    pub family: &'a str,
    pub font_size: f32,
    pub line_height: f32,
    /// Tint for grayscale glyphs. Color glyphs use only its alpha channel.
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
    UnknownFont,
    InvalidGlyph,
    InvalidTokenField(&'static str),
    InvalidGeometry,
    NoUsableFont,
}

impl std::fmt::Display for TextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidGeometry => "invalid text geometry or device scale",
            Self::UnknownFont => "unknown font slot",
            Self::InvalidGlyph => "invalid glyph index",
            Self::InvalidTokenField(field) => {
                return write!(f, "invalid text style token field `{field}`")
            }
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
    faces: Vec<fontdb::ID>,
    rasterizer: Rasterizer,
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
            faces: Vec::new(),
            rasterizer: Rasterizer::new(),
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
        self.shape_weighted(text, style, Weight::NORMAL, origin, wrap_width)
    }

    pub(crate) fn shape_weighted(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        weight: Weight,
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

        let buffer = self.buffer(text, style, weight, wrap_width);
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

    fn buffer(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        weight: Weight,
        wrap_width: Option<f32>,
    ) -> Buffer {
        let metrics = Metrics::new(style.font_size, style.line_height);
        let attrs = Attrs::new()
            .family(Family::Name(style.family))
            .weight(weight);
        let mut buffer = Buffer::new_empty(metrics);
        buffer.set_size(&mut self.fonts, wrap_width, None);
        buffer.set_text(&mut self.fonts, text, attrs, Shaping::Advanced);
        buffer
    }

    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn single_line_caret(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        weight: Weight,
        index: usize,
    ) -> f32 {
        use unicode_segmentation::UnicodeSegmentation;

        let buffer = self.buffer(text, style, weight, None);
        let Some(run) = buffer.layout_runs().next() else {
            return 0.0;
        };
        let mut matching = run
            .glyphs
            .iter()
            .filter(|glyph| {
                if index == text.len() {
                    glyph.end == index
                } else {
                    glyph.start <= index && index < glyph.end
                }
            })
            .peekable();
        let Some(glyph) = matching.peek() else {
            return 0.0;
        };
        let start = glyph.start;
        let end = glyph.end;
        let rtl = glyph.level.is_rtl();
        let (min, max) = matching.fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), glyph| {
            (min.min(glyph.x), max.max(glyph.x + glyph.w))
        });
        let count = text[start..end].graphemes(true).count().max(1);
        let offset = text[start..index].graphemes(true).count() as f32 / count as f32;
        if rtl {
            max - (max - min) * offset
        } else {
            min + (max - min) * offset
        }
    }

    /// Rasterize a glyph from this text system at the supplied device scale.
    /// Returns `None` for glyphs without a bitmap, such as spaces.
    /// Bitmap storage is shared with a bounded least-recently-used cache.
    ///
    /// # Errors
    ///
    /// Returns an error for unknown font slots, indexes outside the glyph ID
    /// range, or invalid coordinates, sizes, and scales. Scaled font sizes
    /// above 2048 pixels exceed the rasterizer's resource limit.
    pub fn rasterize(
        &mut self,
        font: FontId,
        font_size: f32,
        glyph: Glyph,
        scale: f32,
    ) -> Result<Option<RasterizedGlyph>, TextError> {
        let size = font_size * scale;
        let x = glyph.baseline.x * scale;
        let y = glyph.baseline.y * scale;
        let position_range = -2_147_483_648.0..2_147_483_648.0;
        let valid_geometry = scale > 0.0
            && size > 0.0
            && size <= 2048.0
            && position_range.contains(&x)
            && position_range.contains(&y);
        if !valid_geometry {
            return Err(TextError::InvalidGeometry);
        }
        let id = *self
            .faces
            .get(font.0 as usize)
            .ok_or(TextError::UnknownFont)?;
        let glyph_id = u16::try_from(glyph.index).map_err(|_| TextError::InvalidGlyph)?;
        // Match cosmic-text's vertical hinting while keeping horizontal subpixel bins.
        let (key, x, y) = CacheKey::new(id, glyph_id, size, (x, y.trunc()), CacheKeyFlags::empty());
        self.rasterizer.rasterize(&mut self.fonts, key, x, y)
    }

    fn font_slot(&mut self, id: fontdb::ID) -> FontId {
        *self.slots.entry(id).or_insert_with(|| {
            let slot = u32::try_from(self.faces.len()).expect("fontdb face count fits u32");
            self.faces.push(id);
            FontId(slot)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtl_caret_uses_visual_edges_of_the_shaped_line() {
        let font = include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf");
        let mut fonts = TextSystem::from_fonts("he", [font.to_vec()]);
        let style = TextStyle {
            family: "Noto Sans Hebrew",
            font_size: 16.0,
            line_height: 24.0,
            color: [255; 4],
        };
        let text = "שלום";
        let start = fonts.single_line_caret(text, style, Weight::NORMAL, 0);
        let middle = fonts.single_line_caret(text, style, Weight::NORMAL, "של".len());
        let end = fonts.single_line_caret(text, style, Weight::NORMAL, text.len());
        assert!(start > middle && middle > end);
    }
}
