use crate::{Point, Rect};

/// An opaque font-face slot in the producing text system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId(pub u32);

/// A shaped glyph positioned at its baseline in logical viewport coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub index: u32,
    pub baseline: Point,
}

/// A draw command in logical viewport coordinates. Colors use straight-alpha
/// sRGB in RGBA byte order. Commands are drawn in list order, back to front.
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Quad {
        bounds: Rect,
        radius: f32,
        color: [u8; 4],
    },
    /// A rounded quad with a soft edge. Blur is the distance in logical
    /// pixels that the soft edge extends to either side of its outline.
    BlurredQuad {
        bounds: Rect,
        radius: f32,
        blur: f32,
        color: [u8; 4],
    },
    /// Two-stop linear gradient. Endpoints use viewport coordinates. Colors
    /// clamp outside the segment and interpolate in premultiplied linear light.
    /// Coincident endpoints use the end color throughout the quad.
    GradientQuad {
        bounds: Rect,
        radius: f32,
        start: Point,
        end: Point,
        start_color: [u8; 4],
        end_color: [u8; 4],
    },
    GlyphRun {
        font: FontId,
        font_size: f32,
        color: [u8; 4],
        glyphs: Vec<Glyph>,
    },
    /// Clip the enclosed commands. Nested clips intersect with their ancestors.
    Clip {
        bounds: Rect,
        radius: f32,
        children: Vec<Self>,
    },
}
