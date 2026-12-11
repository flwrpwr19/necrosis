use std::{collections::HashMap, num::NonZeroUsize};

use cosmic_text::{
    fontdb, Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, Weight,
};
use lru::LruCache;
use necrosis_layout::{FontId, Glyph, Paint, Point, Size};

use crate::raster::{RasterizedGlyph, Rasterizer};

const LAYOUT_CACHE_CAPACITY: usize = 128;
const MAX_CACHED_TEXT_BYTES: usize = 256;
const MAX_CACHED_FAMILY_BYTES: usize = 128;

#[derive(PartialEq, Eq, Hash)]
struct LayoutKey {
    text: Box<str>,
    family: Box<str>,
    font_size: u32,
    line_height: u32,
    weight: u16,
    wrap_width: Option<u32>,
}

impl LayoutKey {
    fn new(
        text: &str,
        style: TextStyle<'_>,
        weight: Weight,
        wrap_width: Option<f32>,
    ) -> Option<Self> {
        if text.len() > MAX_CACHED_TEXT_BYTES || style.family.len() > MAX_CACHED_FAMILY_BYTES {
            return None;
        }
        Some(Self {
            text: text.into(),
            family: style.family.into(),
            font_size: style.font_size.to_bits(),
            line_height: style.line_height.to_bits(),
            weight: weight.0,
            wrap_width: wrap_width.map(f32::to_bits),
        })
    }
}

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
    layouts: LruCache<LayoutKey, Buffer>,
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
            layouts: LruCache::new(
                NonZeroUsize::new(LAYOUT_CACHE_CAPACITY).expect("nonzero cache capacity"),
            ),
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
        validate_layout(style, wrap_width)?;
        if !origin.x.is_finite() || !origin.y.is_finite() {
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

        with_buffer(
            &mut self.fonts,
            &mut self.layouts,
            text,
            style,
            weight,
            wrap_width,
            |buffer| {
                for run in buffer.layout_runs() {
                    shaped.size.width = shaped.size.width.max(run.line_w);
                    shaped.size.height = run.line_top + run.line_height;
                    for glyph in run.glyphs {
                        let font = font_slot(&mut self.slots, &mut self.faces, glyph.font_id);
                        let positioned = Glyph {
                            index: u32::from(glyph.glyph_id),
                            baseline: Point {
                                x: origin.x + glyph.x + glyph.font_size * glyph.x_offset,
                                y: origin.y + run.line_y + glyph.y
                                    - glyph.font_size * glyph.y_offset,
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
            },
        );
        // cosmic-text's line iterator stops at the final line terminator.
        if text.ends_with(['\r', '\n']) {
            shaped.size.height += style.line_height;
        }
        Ok(shaped)
    }

    pub(crate) fn measure_weighted(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        weight: Weight,
        wrap_width: Option<f32>,
    ) -> Result<Size, TextError> {
        validate_layout(style, wrap_width)?;
        let mut size = Size {
            width: 0.0,
            height: style.line_height,
        };
        if text.is_empty() {
            return Ok(size);
        }
        if !self.has_usable_face {
            return Err(TextError::NoUsableFont);
        }
        with_buffer(
            &mut self.fonts,
            &mut self.layouts,
            text,
            style,
            weight,
            wrap_width,
            |buffer| {
                for run in buffer.layout_runs() {
                    size.width = size.width.max(run.line_w);
                    size.height = run.line_top + run.line_height;
                }
            },
        );
        if text.ends_with(['\r', '\n']) {
            size.height += style.line_height;
        }
        Ok(size)
    }

    pub(crate) fn single_line_caret(
        &mut self,
        text: &str,
        style: TextStyle<'_>,
        weight: Weight,
        index: usize,
    ) -> f32 {
        with_buffer(
            &mut self.fonts,
            &mut self.layouts,
            text,
            style,
            weight,
            None,
            |buffer| caret_offset(buffer, text, index),
        )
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
}

fn validate_layout(style: TextStyle<'_>, wrap_width: Option<f32>) -> Result<(), TextError> {
    if !style.font_size.is_finite()
        || style.font_size <= 0.0
        || !style.line_height.is_finite()
        || style.line_height <= 0.0
        || wrap_width.is_some_and(|width| !width.is_finite() || width < 0.0)
    {
        return Err(TextError::InvalidGeometry);
    }
    Ok(())
}

fn font_slot(
    slots: &mut HashMap<fontdb::ID, FontId>,
    faces: &mut Vec<fontdb::ID>,
    id: fontdb::ID,
) -> FontId {
    *slots.entry(id).or_insert_with(|| {
        let slot = u32::try_from(faces.len()).expect("fontdb face count fits u32");
        faces.push(id);
        FontId(slot)
    })
}

fn with_buffer<T>(
    fonts: &mut FontSystem,
    layouts: &mut LruCache<LayoutKey, Buffer>,
    text: &str,
    style: TextStyle<'_>,
    weight: Weight,
    wrap_width: Option<f32>,
    consume: impl FnOnce(&Buffer) -> T,
) -> T {
    let mut create = || {
        let metrics = Metrics::new(style.font_size, style.line_height);
        let attrs = Attrs::new()
            .family(Family::Name(style.family))
            .weight(weight);
        let mut buffer = Buffer::new_empty(metrics);
        buffer.set_size(fonts, wrap_width, None);
        buffer.set_text(fonts, text, attrs, Shaping::Advanced);
        buffer
    };
    if let Some(key) = LayoutKey::new(text, style, weight, wrap_width) {
        consume(layouts.get_or_insert(key, create))
    } else {
        consume(&create())
    }
}

#[allow(clippy::cast_precision_loss)]
fn caret_offset(buffer: &Buffer, text: &str, index: usize) -> f32 {
    use unicode_segmentation::UnicodeSegmentation;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaping_reuses_layout_across_origins_and_colors() {
        let font = include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf");
        let mut fonts = TextSystem::from_fonts("en", [font.to_vec()]);
        let mut style = TextStyle {
            family: "Noto Sans Hebrew",
            font_size: 16.0,
            line_height: 24.0,
            color: [255; 4],
        };
        let first = fonts.shape("Text", style, Point::default(), None).unwrap();
        style.color = [32, 64, 128, 255];
        let origin = Point { x: 32.0, y: 24.0 };
        let second = fonts.shape("Text", style, origin, None).unwrap();
        assert_eq!(first.size, second.size);
        assert_ne!(first.paint, second.paint);
        assert_eq!(fonts.layouts.len(), 1);
        let mut fresh = TextSystem::from_fonts("en", [font.to_vec()]);
        assert_eq!(second, fresh.shape("Text", style, origin, None).unwrap());
        fonts.shape("Text", style, origin, Some(23.0)).unwrap();
        fonts
            .shape_weighted("Text", style, Weight::BOLD, origin, None)
            .unwrap();
        assert_eq!(fonts.layouts.len(), 3);
    }

    #[test]
    fn shaping_limits_entries_and_bypasses_long_text() {
        let font = include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf");
        let mut fonts = TextSystem::from_fonts("en", [font.to_vec()]);
        let style = TextStyle {
            family: "Noto Sans Hebrew",
            font_size: 16.0,
            line_height: 24.0,
            color: [255; 4],
        };
        fonts
            .shape(
                &"A".repeat(MAX_CACHED_TEXT_BYTES + 1),
                style,
                Point::default(),
                None,
            )
            .unwrap();
        assert!(fonts.layouts.is_empty());
        for text in 0..=LAYOUT_CACHE_CAPACITY {
            fonts
                .shape(&text.to_string(), style, Point::default(), None)
                .unwrap();
        }
        assert_eq!(fonts.layouts.len(), LAYOUT_CACHE_CAPACITY);
    }

    #[test]
    fn measurement_agrees_with_paint_for_empty_wrapped_and_trailing_lines() {
        let font = include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf");
        let mut fonts = TextSystem::from_fonts("en", [font.to_vec()]);
        let style = TextStyle {
            family: "Noto Sans Hebrew",
            font_size: 16.0,
            line_height: 24.0,
            color: [255; 4],
        };
        for text in ["", "Two words", "Two words\n", "שלום 123"] {
            for width in [None, Some(0.0), Some(36.0)] {
                let measured = fonts
                    .measure_weighted(text, style, Weight::NORMAL, width)
                    .unwrap();
                let shaped = fonts.shape(text, style, Point::default(), width).unwrap();
                assert_eq!(measured, shaped.size);
            }
        }
    }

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
