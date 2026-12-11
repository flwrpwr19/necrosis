use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Weak},
};

use lru::LruCache;

use crate::{GlyphBitmap, GlyphFormat, RenderError};

const INITIAL_SIDE: u32 = 256;
const MAX_SIDE: u32 = 4096;
const MAX_RESIDENT_ENTRIES: usize = 16_384;

pub(crate) struct Atlas {
    residency: Residency,
    format: wgpu::TextureFormat,
    // Glyph-free scenes bind a shared one-pixel texture until the first upload.
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Atlas {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let texture = texture(device, format, 1);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            residency: Residency::new(device.limits().max_texture_dimension_2d),
            format,
            texture,
            view,
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bitmaps: &[&Arc<GlyphBitmap>],
    ) -> Result<Vec<u32>, RenderError> {
        let update = self.residency.prepare(bitmaps)?;
        if !update.uploads.is_empty() && self.texture.width() != self.residency.side {
            self.texture = texture(device, self.format, self.residency.side);
            self.view = self
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
        }
        for (bitmap, slot) in &update.uploads {
            let bytes_per_pixel = if bitmap.format == GlyphFormat::Color {
                4
            } else {
                1
            };
            queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: slot & 0xffff,
                        y: slot >> 16,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &bitmap.pixels,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(bitmap.width * bytes_per_pixel),
                    rows_per_image: None,
                },
                crate::extent(bitmap.width, bitmap.height),
            );
        }
        Ok(update.slots)
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat, side: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Necrosis glyph atlas"),
        size: crate::extent(side, side),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Plans scene placement before changing residency. When the atlas runs out of room,
/// place the entire current scene first, then reuse space for recent entries.
struct Residency {
    limit: u32,
    side: u32,
    packing: Shelf,
    entries: LruCache<usize, (Weak<GlyphBitmap>, u32)>,
}

#[derive(Clone, Copy, Default)]
struct Shelf {
    x: u32,
    y: u32,
    row_height: u32,
}

impl Shelf {
    fn place(&mut self, bitmap: &GlyphBitmap, side: u32) -> Option<u32> {
        if bitmap.width > side || bitmap.height > side {
            return None;
        }
        let mut next = *self;
        if next.x + bitmap.width > side {
            next.y += next.row_height;
            next.x = 0;
            next.row_height = 0;
        }
        if next.y + bitmap.height > side {
            return None;
        }
        let slot = next.x | (next.y << 16);
        next.x += bitmap.width;
        next.row_height = next.row_height.max(bitmap.height);
        *self = next;
        Some(slot)
    }
}

struct Update {
    slots: Vec<u32>,
    uploads: Vec<(Arc<GlyphBitmap>, u32)>,
}

impl Residency {
    fn new(device_limit: u32) -> Self {
        let limit = device_limit.min(MAX_SIDE);
        Self {
            limit,
            side: limit.min(INITIAL_SIDE),
            packing: Shelf::default(),
            entries: LruCache::unbounded(),
        }
    }

    fn prepare(&mut self, bitmaps: &[&Arc<GlyphBitmap>]) -> Result<Update, RenderError> {
        let mut side = self.side;
        let (packing, update) = if let Some(plan) = self.plan(bitmaps, self.side, true) {
            plan
        } else {
            let (mut packing, mut update, mut active) = loop {
                if let Some((packing, update)) = self.plan(bitmaps, side, false) {
                    let active = update
                        .uploads
                        .iter()
                        .map(|(bitmap, _)| identity(bitmap))
                        .collect::<HashSet<_>>();
                    break (packing, update, active);
                }
                if side == self.limit {
                    return Err(RenderError::DeviceLimit);
                }
                side = (side * 2).min(self.limit);
            };
            for (id, (bitmap, _)) in &self.entries {
                if update.uploads.len() >= MAX_RESIDENT_ENTRIES {
                    break;
                }
                if active.remove(id) {
                    continue;
                }
                if let Some(bitmap) = bitmap.upgrade() {
                    let Some(slot) = packing.place(&bitmap, side) else {
                        break;
                    };
                    update.uploads.push((bitmap, slot));
                }
            }
            self.entries.clear();
            (packing, update)
        };
        self.side = side;
        self.packing = packing;
        for (bitmap, slot) in update.uploads.iter().rev() {
            self.entries
                .put(identity(bitmap), (Arc::downgrade(bitmap), *slot));
        }
        for bitmap in bitmaps {
            self.entries.promote(&identity(bitmap));
        }
        while self.entries.len() > MAX_RESIDENT_ENTRIES {
            self.entries.pop_lru();
        }
        Ok(update)
    }

    fn plan(
        &self,
        bitmaps: &[&Arc<GlyphBitmap>],
        side: u32,
        reuse: bool,
    ) -> Option<(Shelf, Update)> {
        let mut packing = if reuse {
            self.packing
        } else {
            Shelf::default()
        };
        let mut added = HashMap::new();
        let mut update = Update {
            slots: Vec::with_capacity(bitmaps.len()),
            uploads: Vec::new(),
        };
        for bitmap in bitmaps {
            let id = identity(bitmap);
            let resident = if reuse {
                self.entries.peek(&id).map(|(_, slot)| *slot)
            } else {
                None
            };
            let slot = if let Some(slot) = resident.or_else(|| added.get(&id).copied()) {
                slot
            } else {
                let slot = packing.place(bitmap, side)?;
                added.insert(id, slot);
                update.uploads.push((Arc::clone(bitmap), slot));
                slot
            };
            update.slots.push(slot);
        }
        Some((packing, update))
    }
}

// A resident Weak keeps the allocation address reserved without retaining pixels.
fn identity(bitmap: &Arc<GlyphBitmap>) -> usize {
    Arc::as_ptr(bitmap) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_resident_masks_and_evicts_the_least_recently_used() {
        let square = || {
            Arc::new(GlyphBitmap {
                width: 2,
                height: 2,
                format: GlyphFormat::Mask,
                pixels: vec![255; 4],
            })
        };
        let glyphs: [_; 5] = std::array::from_fn(|_| square());
        let mut cache = Residency::new(4);
        let first = cache
            .prepare(&[&glyphs[0], &glyphs[1], &glyphs[2], &glyphs[3]])
            .unwrap();
        assert_eq!(first.uploads.len(), 4);
        let reused = cache.prepare(&[&glyphs[0], &glyphs[0]]).unwrap();
        assert_eq!(reused.slots, [first.slots[0], first.slots[0]]);
        assert!(reused.uploads.is_empty());

        assert!(matches!(
            cache.prepare(&[&glyphs[0], &glyphs[1], &glyphs[2], &glyphs[3], &glyphs[4]]),
            Err(RenderError::DeviceLimit)
        ));
        assert!(cache.prepare(&[&glyphs[0]]).unwrap().uploads.is_empty());

        let rebuilt = cache.prepare(&[&glyphs[4], &glyphs[0]]).unwrap();
        assert_eq!(rebuilt.uploads.len(), 4);
        // A was just used. B was the oldest entry and is displaced by E.
        assert!(cache.entries.contains(&identity(&glyphs[0])));
        assert!(!cache.entries.contains(&identity(&glyphs[1])));
        assert!(cache
            .prepare(&[&glyphs[4], &glyphs[0]])
            .unwrap()
            .uploads
            .is_empty());
    }
    #[test]
    fn grows_atlas_and_reuploads_resident_glyphs() {
        let bitmap = |width| {
            Arc::new(GlyphBitmap {
                width,
                height: 1,
                format: GlyphFormat::Mask,
                pixels: vec![255; usize::try_from(width).unwrap()],
            })
        };
        let narrow = bitmap(4);
        let wide = bitmap(INITIAL_SIDE + 1);
        let mut cache = Residency::new(INITIAL_SIDE * 2);
        cache.prepare(&[&narrow]).unwrap();

        let grown = cache.prepare(&[&wide]).unwrap();
        assert_eq!(cache.side, INITIAL_SIDE * 2);
        assert_eq!(grown.uploads.len(), 2);
        assert!(Arc::ptr_eq(&grown.uploads[1].0, &narrow));
        let reused = cache.prepare(&[&wide, &narrow]).unwrap();
        assert_eq!(reused.slots, [0, INITIAL_SIDE + 1]);
        assert!(reused.uploads.is_empty());
    }
}
