use std::{collections::BTreeSet, sync::Arc};

use necrosis_layout::{Paint, Point, Rect};

use crate::{GlyphBitmap, GlyphFormat, RasterizedGlyph, RenderError, TextSystem};

const TILE: u32 = 64;
const NO_CLIP: u32 = u32::MAX;
const SHAPE_BYTES: usize = 80;
const COLOR_GLYPH: u32 = 1 << 31;

#[derive(Debug, Clone, PartialEq)]
struct Shape {
    rect: [f32; 4],
    color: [f32; 4],
    end_color: [f32; 4],
    gradient: [f32; 4],
    radius: f32,
    parent: u32,
    blur: f32,
    bitmap: Option<Arc<GlyphBitmap>>,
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
            color: premultiplied(color),
            end_color: [0.0; 4],
            gradient: [0.0; 4],
            radius,
            parent,
            blur: 0.0,
            bitmap: None,
        })
    }

    fn with_blur(mut self, blur: f32, scale: f32) -> Result<Self, RenderError> {
        let blur = blur * scale;
        if !blur.is_finite() || blur < 0.0 {
            return Err(RenderError::InvalidGeometry);
        }
        if blur > 0.0 {
            self.blur = blur.max(0.5);
        }
        let [x, y, width, height] = self.paint_rect();
        if [x, y, width, height, x + width, y + height]
            .iter()
            .all(|value| value.is_finite())
        {
            Ok(self)
        } else {
            Err(RenderError::InvalidGeometry)
        }
    }

    fn paint_rect(&self) -> [f32; 4] {
        let [x, y, width, height] = self.rect;
        if width == 0.0 || height == 0.0 {
            return [x, y, 0.0, 0.0];
        }
        let blur = self.blur;
        [x - blur, y - blur, width + 2.0 * blur, height + 2.0 * blur]
    }

    // Rasterized positions and dimensions are physical pixels.
    #[allow(clippy::cast_precision_loss)]
    fn glyph(image: RasterizedGlyph, color: [u8; 4], parent: u32) -> Self {
        let [x, y] = image.origin;
        Self {
            rect: [
                x as f32,
                y as f32,
                image.bitmap.width as f32,
                image.bitmap.height as f32,
            ],
            color: premultiplied(color),
            end_color: [0.0; 4],
            gradient: [0.0; 4],
            radius: 0.0,
            parent,
            blur: 0.0,
            bitmap: Some(image.bitmap),
        }
    }

    fn encode(&self, bytes: &mut Vec<u8>, atlas: u32) {
        bytes.extend(
            self.rect
                .into_iter()
                .chain(self.color)
                .chain(self.end_color)
                .chain(self.gradient)
                .chain([self.radius])
                .flat_map(f32::to_le_bytes),
        );
        bytes.extend(self.parent.to_le_bytes());
        bytes.extend(self.blur.to_le_bytes());
        bytes.extend(atlas.to_le_bytes());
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
        mut text: Option<&mut TextSystem>,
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
                Some(Paint::BlurredQuad {
                    bounds,
                    radius,
                    blur,
                    color,
                }) => {
                    let shape = Shape::new(*bounds, *radius, *color, *clip, scale)?;
                    scene.quads.push(shape.with_blur(*blur, scale)?);
                }
                Some(Paint::GradientQuad {
                    bounds,
                    radius,
                    start,
                    end,
                    start_color,
                    end_color,
                }) => {
                    let mut shape = Shape::new(*bounds, *radius, *start_color, *clip, scale)?;
                    if let Some(gradient) = gradient_axis(*start, *end, scale)? {
                        shape.gradient = gradient;
                        shape.end_color = premultiplied(*end_color);
                    } else {
                        shape.color = premultiplied(*end_color);
                    }
                    scene.quads.push(shape);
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
                Some(Paint::GlyphRun {
                    font,
                    font_size,
                    color,
                    glyphs,
                }) => {
                    let text = text.as_deref_mut().ok_or(RenderError::GlyphsUnavailable)?;
                    for glyph in glyphs {
                        if let Some(image) = text
                            .rasterize(*font, *font_size, *glyph, scale)
                            .map_err(RenderError::Text)?
                        {
                            if image.bitmap.format == GlyphFormat::SubpixelMask {
                                return Err(RenderError::UnsupportedGlyphFormat);
                            }
                            scene.quads.push(Shape::glyph(image, *color, *clip));
                        }
                    }
                }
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
                    let [x, y, w, h] = shape.paint_rect();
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

    pub fn bitmaps(&self, format: GlyphFormat) -> impl Iterator<Item = &Arc<GlyphBitmap>> {
        self.quads
            .iter()
            .filter_map(|shape| shape.bitmap.as_ref())
            .filter(move |bitmap| bitmap.format == format)
    }

    pub fn buffers(
        &self,
        limit: usize,
        clear_quad: bool,
        atlas_slots: [&[u32]; 2],
    ) -> Result<[Vec<u8>; 2], RenderError> {
        let encode = |shapes: &[Shape], prefix: Option<Shape>, slots: [&[u32]; 2]| {
            let size = shapes
                .len()
                .saturating_add(usize::from(prefix.is_some()))
                .max(1)
                .checked_mul(SHAPE_BYTES)
                .filter(|&n| n <= limit)
                .ok_or(RenderError::DeviceLimit)?;
            let mut bytes = Vec::with_capacity(size);
            if let Some(shape) = prefix {
                shape.encode(&mut bytes, u32::MAX);
            }
            let [mut masks, mut colors] = slots.map(|slots| slots.iter().copied());
            for shape in shapes {
                let atlas_slot = match shape.bitmap.as_ref().map(|bitmap| bitmap.format) {
                    Some(GlyphFormat::Mask) => masks.next().ok_or(RenderError::DeviceLimit)?,
                    Some(GlyphFormat::Color) => {
                        colors.next().ok_or(RenderError::DeviceLimit)? | COLOR_GLYPH
                    }
                    Some(GlyphFormat::SubpixelMask) => {
                        return Err(RenderError::UnsupportedGlyphFormat)
                    }
                    None => u32::MAX,
                };
                shape.encode(&mut bytes, atlas_slot);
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
            color: premultiplied(self.clear),
            end_color: [0.0; 4],
            gradient: [0.0; 4],
            radius: 0.0,
            parent: NO_CLIP,
            blur: 0.0,
            bitmap: None,
        });
        let quads = encode(&self.quads, background, atlas_slots)?;
        let clips = encode(&self.clips, None, [&[], &[]])?;
        Ok([quads, clips])
    }
}

// Calculate the projection in f64 so squaring a finite f32 axis cannot overflow.
#[allow(clippy::cast_possible_truncation)]
fn gradient_axis(start: Point, end: Point, scale: f32) -> Result<Option<[f32; 4]>, RenderError> {
    let [x, y, ex, ey] = [start.x, start.y, end.x, end.y].map(|coordinate| coordinate * scale);
    if [x, y, ex, ey]
        .iter()
        .any(|coordinate| !coordinate.is_finite())
    {
        return Err(RenderError::InvalidGeometry);
    }
    let dx = f64::from(ex) - f64::from(x);
    let dy = f64::from(ey) - f64::from(y);
    let length_squared = dx * dx + dy * dy;
    if length_squared == 0.0 {
        return Ok(None);
    }
    let axis = [
        x,
        y,
        (dx / length_squared) as f32,
        (dy / length_squared) as f32,
    ];
    if axis.iter().all(|coordinate| coordinate.is_finite()) {
        Ok(Some(axis))
    } else {
        Err(RenderError::InvalidGeometry)
    }
}

fn premultiplied(color: [u8; 4]) -> [f32; 4] {
    let [r, g, b, a] = linear_color(color);
    [r * a, g * a, b * a, a]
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
    use necrosis_layout::Size;

    use super::*;

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            origin: Point { x, y },
            size: Size { width, height },
        }
    }

    fn quad(bounds: Rect, color: [u8; 4]) -> Paint {
        Paint::Quad {
            bounds,
            radius: 0.0,
            color,
        }
    }

    fn render_list(paint: &[Paint]) -> Scene {
        Scene::new((256, 128), 1.0, [0; 4], paint, None).unwrap()
    }

    fn scene(x: f32) -> Scene {
        render_list(&[quad(bounds(x, 2.0, 8.0, 8.0), [255; 4])])
    }

    #[test]
    fn moving_quad_damages_old_and_new_tiles() {
        assert_eq!(
            scene(130.0).damage_from(&scene(2.0)),
            Damage::Tiles(vec![[0, 0, 64, 64], [128, 0, 64, 64],])
        );
    }

    #[test]
    fn identical_paint_keeps_all_tiles_clean() {
        assert_eq!(scene(2.0).damage_from(&scene(2.0)), Damage::Tiles(vec![]));
    }

    #[test]
    fn color_change_dirties_only_the_quad_tile() {
        let changed = render_list(&[quad(bounds(2.0, 2.0, 8.0, 8.0), [255, 0, 0, 255])]);
        assert_eq!(
            changed.damage_from(&scene(2.0)),
            Damage::Tiles(vec![[0, 0, 64, 64]])
        );
    }

    #[test]
    fn removing_the_last_quad_invalidates_its_old_pixels() {
        let paint = [quad(bounds(2.0, 66.0, 8.0, 8.0), [255; 4])];
        assert_eq!(
            render_list(&[]).damage_from(&render_list(&paint)),
            Damage::Tiles(vec![[0, 64, 64, 64]])
        );
    }

    #[test]
    fn moving_a_quad_between_offscreen_positions_keeps_the_target_clean() {
        assert_eq!(
            scene(256.0).damage_from(&scene(-8.0)),
            Damage::Tiles(vec![])
        );
    }

    #[test]
    fn crossing_the_left_edge_invalidates_only_visible_tiles() {
        assert_eq!(
            scene(-4.0).damage_from(&scene(-8.0)),
            Damage::Tiles(vec![[0, 0, 64, 64]])
        );
    }

    #[test]
    fn a_zero_width_quad_has_no_blur_damage() {
        let empty = render_list(&[Paint::BlurredQuad {
            bounds: bounds(64.0, 64.0, 0.0, 8.0),
            radius: 0.0,
            blur: 8.0,
            color: [255; 4],
        }]);
        assert_eq!(empty.damage_from(&render_list(&[])), Damage::Tiles(vec![]));
    }

    #[test]
    fn blur_at_a_tile_corner_dirties_all_four_neighbors() {
        let blurred = render_list(&[Paint::BlurredQuad {
            bounds: bounds(66.0, 66.0, 8.0, 8.0),
            radius: 2.0,
            blur: 4.0,
            color: [255; 4],
        }]);
        assert_eq!(
            blurred.damage_from(&render_list(&[])),
            Damage::Tiles(vec![
                [0, 0, 64, 64],
                [0, 64, 64, 64],
                [64, 0, 64, 64],
                [64, 64, 64, 64],
            ])
        );
    }

    #[test]
    fn edge_tile_scissor_ends_at_the_actual_target_extent() {
        let extent = (131, 65);
        let old = Scene::new(extent, 1.0, [0; 4], &[], None).unwrap();
        let paint = [quad(bounds(129.0, 64.0, 12.0, 12.0), [255; 4])];
        let new = Scene::new(extent, 1.0, [0; 4], &paint, None).unwrap();
        assert_eq!(new.damage_from(&old), Damage::Tiles(vec![[128, 64, 3, 1]]));
    }

    #[test]
    fn a_change_touching_every_tile_uses_a_full_repaint() {
        let paint = [quad(bounds(0.0, 0.0, 256.0, 128.0), [255; 4])];
        assert_eq!(
            render_list(&paint).damage_from(&render_list(&[])),
            Damage::Full
        );
    }

    #[test]
    fn target_resize_invalidates_even_an_empty_scene() {
        let resized = Scene::new((256, 129), 1.0, [0; 4], &[], None).unwrap();
        assert_eq!(resized.damage_from(&render_list(&[])), Damage::Full);
    }

    #[test]
    fn clear_color_change_invalidates_the_entire_target() {
        let changed = Scene::new((256, 128), 1.0, [0, 0, 0, 255], &[], None).unwrap();
        assert_eq!(changed.damage_from(&render_list(&[])), Damage::Full);
    }

    #[test]
    fn moving_an_ancestor_clip_invalidates_unchanged_children() {
        let clipped = |width| {
            render_list(&[Paint::Clip {
                bounds: bounds(0.0, 0.0, width, 100.0),
                radius: 0.0,
                children: vec![Paint::Clip {
                    bounds: bounds(8.0, 8.0, 100.0, 100.0),
                    radius: 0.0,
                    children: vec![quad(bounds(8.0, 8.0, 80.0, 80.0), [255; 4])],
                }],
            }])
        };
        assert_eq!(clipped(32.0).damage_from(&clipped(64.0)), Damage::Full);
    }

    #[test]
    fn a_dpi_change_uses_old_and_new_physical_coverage() {
        let paint = [quad(bounds(40.0, 2.0, 8.0, 8.0), [255; 4])];
        let hidpi = Scene::new((256, 128), 2.0, [0; 4], &paint, None).unwrap();
        assert_eq!(
            hidpi.damage_from(&render_list(&paint)),
            Damage::Tiles(vec![[0, 0, 64, 64], [64, 0, 64, 64]])
        );
    }

    #[test]
    fn scaled_geometry_must_remain_finite() {
        let paint = [quad(bounds(f32::MAX, 2.0, 8.0, 8.0), [255; 4])];
        assert_eq!(
            Scene::new((256, 128), 2.0, [0; 4], &paint, None),
            Err(RenderError::InvalidGeometry)
        );
    }

    #[test]
    fn a_degenerate_gradient_has_the_same_coverage_and_color_as_its_end_stop() {
        let bounds = bounds(2.0, 2.0, 8.0, 8.0);
        let point = Point { x: 2.0, y: 2.0 };
        let end_color = [0, 0, 255, 128];
        let gradient = render_list(&[Paint::GradientQuad {
            bounds,
            radius: 0.0,
            start: point,
            end: point,
            start_color: [255, 0, 0, 255],
            end_color,
        }]);
        assert_eq!(gradient, render_list(&[quad(bounds, end_color)]));
    }
}
