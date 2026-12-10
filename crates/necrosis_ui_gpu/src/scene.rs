use std::collections::BTreeSet;

use necrosis_layout::{Paint, Rect};

use crate::RenderError;

const TILE: u32 = 64;
const NO_CLIP: u32 = u32::MAX;

#[derive(Debug, Clone, PartialEq)]
struct Shape {
    rect: [f32; 4],
    color: [f32; 4],
    radius: f32,
    parent: u32,
}

impl Shape {
    fn new(
        bounds: Rect,
        radius: f32,
        color: [u8; 4],
        parent: u32,
        scale: f32,
    ) -> Result<Self, RenderError> {
        let rect = [
            bounds.origin.x,
            bounds.origin.y,
            bounds.size.width,
            bounds.size.height,
        ]
        .map(|value| value * scale);
        let radius = radius * scale;
        if rect.iter().any(|n| !n.is_finite())
            || !(rect[0] + rect[2]).is_finite()
            || !(rect[1] + rect[3]).is_finite()
            || rect[2] < 0.0
            || rect[3] < 0.0
            || !radius.is_finite()
            || radius < 0.0
        {
            return Err(RenderError::InvalidGeometry);
        }
        Ok(Self {
            rect,
            color: linear_color(color),
            radius,
            parent,
        })
    }

    fn encode(&self, bytes: &mut Vec<u8>) {
        bytes.extend(
            self.rect
                .into_iter()
                .chain(self.color)
                .chain([self.radius])
                .flat_map(f32::to_le_bytes),
        );
        bytes.extend(self.parent.to_le_bytes());
        bytes.extend([0; 8]);
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Damage {
    Full,
    Tiles(Vec<[u32; 4]>),
}

#[derive(Debug, PartialEq)]
pub(crate) struct Scene {
    pub extent: (u32, u32),
    pub clear: [u8; 4],
    quads: Vec<Shape>,
    clips: Vec<Shape>,
}

impl Scene {
    pub fn new(
        extent: (u32, u32),
        scale: f32,
        clear: [u8; 4],
        paint: &[Paint],
    ) -> Result<Self, RenderError> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RenderError::InvalidGeometry);
        }
        let mut scene = Self {
            extent,
            clear,
            quads: Vec::new(),
            clips: Vec::new(),
        };
        let mut stack = vec![(NO_CLIP, paint.iter())];
        while let Some((clip, iter)) = stack.last_mut() {
            match iter.next() {
                Some(Paint::Quad {
                    bounds,
                    radius,
                    color,
                }) => {
                    scene
                        .quads
                        .push(Shape::new(*bounds, *radius, *color, *clip, scale)?);
                }
                Some(Paint::Clip {
                    bounds,
                    radius,
                    children,
                }) => {
                    let index =
                        u32::try_from(scene.clips.len()).map_err(|_| RenderError::DeviceLimit)?;
                    scene
                        .clips
                        .push(Shape::new(*bounds, *radius, [0; 4], *clip, scale)?);
                    stack.push((index, children.iter()));
                }
                Some(Paint::GlyphRun { .. }) => return Err(RenderError::GlyphsUnavailable),
                None => {
                    stack.pop();
                }
            }
        }
        Ok(scene)
    }

    pub fn damage_from(&self, previous: &Self) -> Damage {
        if self.extent != previous.extent
            || self.clear != previous.clear
            || self.clips != previous.clips
        {
            return Damage::Full;
        }
        let mut dirty = BTreeSet::new();
        let (width, height) = self.extent;
        for index in 0..self.quads.len().max(previous.quads.len()) {
            let old = previous.quads.get(index);
            let new = self.quads.get(index);
            if old != new {
                for shape in [old, new].into_iter().flatten() {
                    let [x, y, w, h] = shape.rect;
                    if let (Some(xs), Some(ys)) =
                        (tile_range(x, w, width), tile_range(y, h, height))
                    {
                        for ty in ys {
                            dirty.extend(xs.clone().map(|tx| (tx, ty)));
                        }
                    }
                }
            }
        }
        if dirty.len() == (width.div_ceil(TILE) * height.div_ceil(TILE)) as usize {
            return Damage::Full;
        }
        Damage::Tiles(
            dirty
                .into_iter()
                .map(|(tx, ty)| {
                    let (x, y) = (tx * TILE, ty * TILE);
                    [x, y, (width - x).min(TILE), (height - y).min(TILE)]
                })
                .collect(),
        )
    }

    pub fn count(&self) -> Result<u32, RenderError> {
        u32::try_from(self.quads.len()).map_err(|_| RenderError::DeviceLimit)
    }

    pub fn buffers(&self, limit: usize, clear_quad: bool) -> Result<[Vec<u8>; 2], RenderError> {
        let encode = |shapes: &[Shape], prefix: Option<Shape>| {
            let size = shapes
                .len()
                .saturating_add(usize::from(prefix.is_some()))
                .max(1)
                .checked_mul(48)
                .filter(|&n| n <= limit)
                .ok_or(RenderError::DeviceLimit)?;
            let mut bytes = Vec::with_capacity(size);
            if let Some(shape) = prefix {
                shape.encode(&mut bytes);
            }
            for shape in shapes {
                shape.encode(&mut bytes);
            }
            if bytes.is_empty() {
                bytes.resize(size, 0);
            }
            Ok(bytes)
        };
        let (width, height) = self.extent;
        let width = u16::try_from(width).map_err(|_| RenderError::DeviceLimit)?;
        let height = u16::try_from(height).map_err(|_| RenderError::DeviceLimit)?;
        let background = clear_quad.then(|| Shape {
            rect: [0.0, 0.0, f32::from(width), f32::from(height)],
            color: linear_color(self.clear),
            radius: 0.0,
            parent: NO_CLIP,
        });
        let quads = encode(&self.quads, background)?;
        let clips = encode(&self.clips, None)?;
        Ok([quads, clips])
    }
}

// Device-sized pixel coordinates fit exactly in f32. Clamp before converting.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn tile_range(origin: f32, length: f32, limit: u32) -> Option<std::ops::Range<u32>> {
    if length == 0.0 {
        return None;
    }
    let start = origin.floor().clamp(0.0, limit as f32) as u32;
    let end = (origin + length).ceil().clamp(0.0, limit as f32) as u32;
    (start < end).then(|| start / TILE..end.div_ceil(TILE))
}

pub(crate) fn linear_color(color: [u8; 4]) -> [f32; 4] {
    let mut rgba = color.map(|channel| f32::from(channel) / 255.0);
    for channel in &mut rgba[..3] {
        *channel = if *channel <= 0.04045 {
            *channel / 12.92
        } else {
            ((*channel + 0.055) / 1.055).powf(2.4)
        };
    }
    rgba
}

#[cfg(test)]
mod tests {
    use necrosis_layout::{Point, Size};

    use super::*;

    fn scene(x: f32) -> Scene {
        Scene::new(
            (256, 128),
            1.0,
            [0; 4],
            &[Paint::Quad {
                bounds: Rect {
                    origin: Point { x, y: 2.0 },
                    size: Size {
                        width: 8.0,
                        height: 8.0,
                    },
                },
                radius: 0.0,
                color: [255; 4],
            }],
        )
        .unwrap()
    }

    #[test]
    fn moving_quad_damages_old_and_new_tiles() {
        assert_eq!(
            scene(130.0).damage_from(&scene(2.0)),
            Damage::Tiles(vec![[0, 0, 64, 64], [128, 0, 64, 64],])
        );
    }
}
