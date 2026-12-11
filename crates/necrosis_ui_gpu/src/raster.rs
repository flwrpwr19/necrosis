use std::sync::Arc;

use cosmic_text::{CacheKey, FontSystem, SwashCache, SwashContent, SwashImage};
use lru::LruCache;

use crate::TextError;

const MAX_ENTRIES: usize = 4096;
const MAX_BITMAP_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphFormat {
    /// One coverage byte per pixel.
    Mask,
    /// Four subpixel coverage bytes per pixel.
    SubpixelMask,
    /// Four straight-alpha sRGB bytes per pixel in RGBA order.
    Color,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GlyphBitmap {
    pub width: u32,
    pub height: u32,
    pub format: GlyphFormat,
    /// Tightly packed rows, from top to bottom.
    pub pixels: Vec<u8>,
}

#[derive(Debug)]
pub struct RasterizedGlyph {
    /// Top-left corner in physical pixels relative to the viewport.
    pub origin: [i32; 2],
    pub bitmap: Arc<GlyphBitmap>,
}

#[derive(Clone)]
struct CachedGlyph {
    left: i32,
    top: i32,
    bitmap: Arc<GlyphBitmap>,
}

pub(crate) struct Rasterizer {
    swash: SwashCache,
    cache: LruCache<CacheKey, Option<CachedGlyph>>,
    bytes: usize,
}

impl Rasterizer {
    pub(crate) fn new() -> Self {
        Self {
            swash: SwashCache::new(),
            cache: LruCache::unbounded(),
            bytes: 0,
        }
    }

    pub(crate) fn rasterize(
        &mut self,
        fonts: &mut FontSystem,
        key: CacheKey,
        x: i32,
        y: i32,
    ) -> Result<Option<RasterizedGlyph>, TextError> {
        let image = if let Some(image) = self.cache.get(&key) {
            image.clone()
        } else {
            let image = self
                .swash
                .get_image_uncached(fonts, key)
                .and_then(make_bitmap);
            self.cache_image(key, image.clone());
            image
        };
        let Some(image) = image else {
            return Ok(None);
        };
        let left = x
            .checked_add(image.left)
            .ok_or(TextError::InvalidGeometry)?;
        let top = y.checked_sub(image.top).ok_or(TextError::InvalidGeometry)?;
        Ok(Some(RasterizedGlyph {
            origin: [left, top],
            bitmap: image.bitmap,
        }))
    }

    fn cache_image(&mut self, key: CacheKey, image: Option<CachedGlyph>) {
        let bytes = bitmap_bytes(image.as_ref());
        if bytes > MAX_BITMAP_BYTES {
            return;
        }
        while self.cache.len() >= MAX_ENTRIES || self.bytes + bytes > MAX_BITMAP_BYTES {
            let Some((_, old)) = self.cache.pop_lru() else {
                break;
            };
            self.bytes -= bitmap_bytes(old.as_ref());
        }
        self.bytes += bytes;
        self.cache.put(key, image);
    }
}

fn bitmap_bytes(image: Option<&CachedGlyph>) -> usize {
    image.map_or(0, |glyph| glyph.bitmap.pixels.len())
}

fn make_bitmap(mut image: SwashImage) -> Option<CachedGlyph> {
    let placement = image.placement;
    if placement.width == 0 || placement.height == 0 {
        return None;
    }
    // Swash composites COLR layers into premultiplied sRGB bytes. Embedded
    // PNG strikes already supply straight RGBA. Normalize before GPU decoding.
    if matches!(image.source, swash::scale::Source::ColorOutline(_)) {
        for pixel in image.data.chunks_exact_mut(4) {
            let alpha = u16::from(pixel[3]);
            if alpha != 0 {
                for channel in &mut pixel[..3] {
                    let straight = (u16::from(*channel) * 255 + alpha / 2) / alpha;
                    *channel = u8::try_from(straight).unwrap_or(255);
                }
            }
        }
    }
    Some(CachedGlyph {
        left: placement.left,
        top: placement.top,
        bitmap: Arc::new(GlyphBitmap {
            width: placement.width,
            height: placement.height,
            format: match image.content {
                SwashContent::Mask => GlyphFormat::Mask,
                SwashContent::SubpixelMask => GlyphFormat::SubpixelMask,
                SwashContent::Color => GlyphFormat::Color,
            },
            pixels: image.data,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic_text::{fontdb, CacheKeyFlags};

    #[test]
    fn bitmap_cache_evicts_least_recently_used_entries() {
        let mut rasterizer = Rasterizer::new();
        let key = |id| {
            CacheKey::new(
                fontdb::ID::dummy(),
                id,
                16.0,
                (0.0, 0.0),
                CacheKeyFlags::empty(),
            )
            .0
        };
        let bitmap = || CachedGlyph {
            left: 0,
            top: 0,
            bitmap: Arc::new(GlyphBitmap {
                width: 2048,
                height: 1024,
                format: GlyphFormat::Mask,
                pixels: vec![0; MAX_BITMAP_BYTES / 2],
            }),
        };

        rasterizer.cache_image(key(1), Some(bitmap()));
        rasterizer.cache_image(key(2), Some(bitmap()));
        assert!(rasterizer.cache.get(&key(1)).is_some());
        rasterizer.cache_image(key(3), Some(bitmap()));

        assert!(!rasterizer.cache.contains(&key(2)));
        assert!(rasterizer.cache.contains(&key(1)));
        assert!(rasterizer.cache.contains(&key(3)));
        assert_eq!(rasterizer.bytes, MAX_BITMAP_BYTES);
    }

    #[test]
    fn cache_bounds_entries_for_empty_glyphs() {
        let mut rasterizer = Rasterizer::new();
        let key = |id| {
            CacheKey::new(
                fontdb::ID::dummy(),
                id,
                16.0,
                (0.0, 0.0),
                CacheKeyFlags::empty(),
            )
            .0
        };
        for id in 0..=MAX_ENTRIES {
            rasterizer.cache_image(key(u16::try_from(id).unwrap()), None);
        }
        assert!(!rasterizer.cache.contains(&key(0)));
        assert_eq!(rasterizer.cache.len(), MAX_ENTRIES);
        assert_eq!(rasterizer.bytes, 0);
    }
}
