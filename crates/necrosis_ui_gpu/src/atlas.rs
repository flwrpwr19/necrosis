use std::{collections::HashMap, sync::Arc};

use crate::{GlyphBitmap, RenderError};

/// Packs the unique masks referenced by one submitted scene. Locations use
/// two packed 16-bit coordinates and the shader performs integer texel loads.
pub(crate) struct Atlas<'a> {
    pub slots: Vec<u32>,
    masks: Vec<(&'a GlyphBitmap, [u32; 2])>,
    width: u32,
    height: u32,
}

impl<'a> Atlas<'a> {
    pub fn empty() -> Self {
        Self {
            slots: Vec::new(),
            masks: Vec::new(),
            width: 1,
            height: 1,
        }
    }

    pub fn pack(
        bitmaps: impl Iterator<Item = Option<&'a Arc<GlyphBitmap>>>,
        device_limit: u32,
    ) -> Result<Self, RenderError> {
        let limit = device_limit.min(4096);
        let mut packed = Self::empty();
        let mut locations = HashMap::new();
        let (mut x, mut y, mut row_height) = (0, 0, 0);
        for bitmap in bitmaps {
            let Some(bitmap) = bitmap else {
                packed.slots.push(u32::MAX);
                continue;
            };
            let identity = Arc::as_ptr(bitmap);
            if let Some(&slot) = locations.get(&identity) {
                packed.slots.push(slot);
                continue;
            }
            if bitmap.width > limit || bitmap.height > limit {
                return Err(RenderError::DeviceLimit);
            }
            if x + bitmap.width > limit {
                y += row_height;
                x = 0;
                row_height = 0;
            }
            if y + bitmap.height > limit {
                return Err(RenderError::DeviceLimit);
            }
            let slot = x | (y << 16);
            locations.insert(identity, slot);
            packed.slots.push(slot);
            packed.masks.push((bitmap, [x, y]));
            x += bitmap.width;
            row_height = row_height.max(bitmap.height);
            packed.width = packed.width.max(x);
            packed.height = packed.height.max(y + row_height);
        }
        Ok(packed)
    }

    pub fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Necrosis glyph mask atlas"),
            size: crate::extent(self.width, self.height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (bitmap, [x, y]) in &self.masks {
            queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: *x, y: *y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &bitmap.pixels,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(bitmap.width),
                    rows_per_image: None,
                },
                crate::extent(bitmap.width, bitmap.height),
            );
        }
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    pub fn is_empty(&self) -> bool {
        self.masks.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GlyphFormat;

    #[test]
    fn packs_unique_masks_and_rejects_overflow() {
        let square = || {
            Arc::new(GlyphBitmap {
                width: 2,
                height: 2,
                format: GlyphFormat::Mask,
                pixels: vec![255; 4],
            })
        };
        let a = square();
        let b = square();
        let c = square();
        let inputs = [Some(&a), None, Some(&b), Some(&a), Some(&c)];
        let atlas = Atlas::pack(inputs.into_iter(), 4).unwrap();
        assert_eq!(atlas.slots, [0, u32::MAX, 2, 0, 2 << 16]);
        assert_eq!(atlas.masks.len(), 3);
        assert_eq!((atlas.width, atlas.height), (4, 4));
        assert!(matches!(
            Atlas::pack(inputs.into_iter(), 3),
            Err(RenderError::DeviceLimit)
        ));
    }
}
