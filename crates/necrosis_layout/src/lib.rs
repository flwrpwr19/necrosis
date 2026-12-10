//! Shared native UI interfaces for layout engines and renderers.
//!
//! A layout engine writes measurements back into the tree. Node IDs identify
//! nodes for the lifetime of the tree, including when measurements change.
//!
//! ```
//! use necrosis_layout::{LayoutBox, LayoutMode, LayoutStyle, LayoutTree, Point, Rect, Size};
//!
//! let mut tree = LayoutTree::new(LayoutStyle { mode: LayoutMode::Column, ..LayoutStyle::default() });
//! let root = tree.root();
//! let child = tree.append(root, LayoutStyle::default()).unwrap();
//! assert!(tree.node(child).unwrap().layout().is_none());
//!
//! let size = Size { width: 160.0, height: 24.0 };
//! *tree.layout_mut(child).unwrap() = Some(LayoutBox {
//!     bounds: Rect { origin: Point { x: 8.0, y: 12.0 }, size },
//!     content_size: size,
//!     first_baseline: Some(18.0),
//! });
//! assert_eq!(tree.node(root).unwrap().children(), &[child]);
//! assert_eq!(tree.node(child).unwrap().parent(), Some(root));
//! assert_eq!(tree.node(child).unwrap().layout().unwrap().bounds.origin.y, 12.0);
//! ```
//!
//! A renderer consumes paint commands in order. A clip encloses its own
//! commands, so it cannot affect a following sibling by leaving a stack open.
//!
//! ```
//! use necrosis_layout::{FontId, Glyph, Paint, Point, Rect, Size};
//!
//! let bounds = Rect { origin: Point::default(), size: Size { width: 160.0, height: 24.0 } };
//! let color = [240, 240, 240, 255];
//! let display_list = [
//!     Paint::Quad { bounds, color: [20, 20, 20, 255], radius: 4.0 },
//!     Paint::Clip { bounds, radius: 0.0, children: vec![Paint::GlyphRun {
//!         font: FontId(0),
//!         font_size: 16.0,
//!         color,
//!         glyphs: vec![Glyph { index: 36, baseline: Point { x: 8.0, y: 18.0 } }],
//!     }] },
//! ];
//! assert!(matches!(&display_list[1], Paint::Clip { children, .. } if children.len() == 1));
//! ```

mod hierarchy;
mod paint;
mod skeleton;

pub use hierarchy::{
    Align, Justify, LayoutBox, LayoutMode, LayoutNode, LayoutStyle, LayoutTree, NodeId,
};
pub use paint::{FontId, Glyph, Paint};
pub use skeleton::{LayoutEngine, LayoutError, LayoutReport, WidthRule};

/// A position in logical pixels, with positive axes pointing right and down.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Width and height in logical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

/// A rectangle in logical pixels. The containing type specifies its coordinate space.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}
