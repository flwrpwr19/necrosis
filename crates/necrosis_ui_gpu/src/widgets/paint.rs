use std::error::Error;

use cosmic_text::Weight;
use necrosis_layout::{LayoutMode, NodeId, Paint, Point, Rect, Size};

use crate::{TextStyle, TextSystem};

use super::{interaction::caret_boundary, Geometry, ScrollRegion, Widget, WidgetTree};

const INSET: f32 = 8.0;

impl WidgetTree {
    /// Measure widgets and produce the paint list for the viewport. A successful
    /// frame also commits clipped geometry for subsequent input events.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid layout geometry or text that cannot be shaped.
    pub fn frame(
        &mut self,
        viewport: Size,
        fonts: &mut TextSystem,
        style: TextStyle<'_>,
    ) -> Result<Vec<Paint>, Box<dyn Error>> {
        let mut labels = Vec::new();
        for (&id, widget) in &self.widgets {
            let Some(content) = widget.content() else {
                continue;
            };
            let Some(node) = self.layout.node(id) else {
                continue;
            };
            let layout = node.style();
            let (style, weight) = resolve_style(&self.typography, id, style)?;
            let width = matches!(widget, Widget::Text(_))
                .then(|| (layout.width.unwrap_or(viewport.width) - layout.padding * 2.0).max(0.0));
            let mut size = fonts
                .shape_weighted(content, style, weight, Point::default(), width)?
                .size;
            if let Some(width) = width {
                if layout.height.is_none() {
                    labels.push((id, content, width, size, style, weight));
                }
                let narrow = fonts
                    .shape_weighted(content, style, weight, Point::default(), Some(0.0))?
                    .size
                    .width;
                let _ = self.layout.set_intrinsic_min_width(id, Some(narrow));
            }
            match widget {
                Widget::Button { .. } => {
                    size.width += 2.0 * INSET;
                    size.height += 2.0 * INSET;
                }
                Widget::Input { .. } => {
                    size.width = 160.0;
                    size.height = style.line_height + 2.0 * INSET;
                }
                _ => {}
            }
            let _ = self.layout.set_intrinsic_size(id, size);
        }
        self.engine.layout(&mut self.layout, viewport, &[])?;
        let mut reflow = false;
        for (id, content, assumed, mut size, style, weight) in labels {
            let Some(node) = self.layout.node(id) else {
                continue;
            };
            let Some(boxed) = node.layout() else { continue };
            let width = (boxed.bounds.size.width - 2.0 * node.style().padding).max(0.0);
            if width + f32::EPSILON < assumed {
                let height = fonts
                    .shape_weighted(content, style, weight, Point::default(), Some(width))?
                    .size
                    .height;
                if (size.height - height).abs() > f32::EPSILON {
                    size.height = height;
                    let _ = self.layout.set_intrinsic_size(id, size);
                    reflow = true;
                }
            }
        }
        if reflow {
            self.engine.layout(&mut self.layout, viewport, &[])?;
        }
        let mut motion = std::mem::take(&mut self.motion);
        motion.begin_frame();
        let mut frame = Frame {
            tree: self,
            motion: &mut motion,
            fonts,
            style,
            geometry: Geometry::default(),
        };
        let origin = Point::default();
        let mut paint = frame.visit(
            self.root(),
            origin,
            Rect {
                origin,
                size: viewport,
            },
        );
        if let Ok(paint) = &mut paint {
            frame.motion.finish_frame(paint);
            self.geometry = frame.geometry;
        }
        self.motion = motion;
        for region in &self.geometry.scrolls {
            self.offsets.insert(region.node, region.offset);
        }
        paint
    }
}

struct Frame<'tree, 'style> {
    tree: &'tree WidgetTree,
    motion: &'tree mut crate::native_motion::Motion,
    fonts: &'tree mut TextSystem,
    style: TextStyle<'style>,
    geometry: Geometry,
}

impl Frame<'_, '_> {
    fn visit(
        &mut self,
        id: NodeId,
        parent: Point,
        clip: Rect,
    ) -> Result<Vec<Paint>, Box<dyn Error>> {
        let Some(node) = self.tree.layout.node(id) else {
            return Ok(Vec::new());
        };
        if node.is_hidden() {
            return Ok(Vec::new());
        }
        let Some(measured) = node.layout() else {
            return Ok(Vec::new());
        };
        let mut bounds = measured.bounds;
        bounds.origin.x += parent.x;
        bounds.origin.y += parent.y;
        let effect = self
            .motion
            .sample(id, node.parent(), bounds, measured.bounds.origin);
        let bounds = effect.bounds;
        let visible = intersection(bounds, clip);
        let widget = &self.tree.widgets[&id];
        if let Some(visible) = visible {
            self.geometry.visible.push((id, visible));
            if matches!(widget, Widget::Button { .. } | Widget::Input { .. }) {
                self.geometry.controls.push((id, visible));
            }
        }
        if let Some(content) = widget.content() {
            let paint = self.leaf(id, widget, content, bounds, node.style().padding)?;
            let paint = effect.paint(paint);
            self.motion.capture(id, node.parent(), &paint);
            return Ok(paint);
        }
        let appearance = self.tree.appearance.get(&id);
        let mut paint = Vec::new();
        if let Some(color) = appearance.and_then(|style| style.background) {
            paint.push(Paint::Quad {
                bounds,
                color,
                radius: appearance
                    .and_then(|style| style.radius)
                    .unwrap_or_default(),
            });
        }
        if node.style().mode == LayoutMode::Scroll {
            let Some(visible) = visible else {
                return Ok(Vec::new());
            };
            let limit = (measured.content_size.height - bounds.size.height).max(0.0);
            let offset = self
                .tree
                .offsets
                .get(&id)
                .copied()
                .unwrap_or_default()
                .clamp(0.0, limit);
            self.geometry.scrolls.push(ScrollRegion {
                node: id,
                visible,
                offset,
                limit,
            });
            let origin = Point {
                x: bounds.origin.x,
                y: bounds.origin.y - offset,
            };
            let mut children = Vec::new();
            for &child in node.children() {
                children.extend(self.visit(child, origin, visible)?);
            }
            paint.push(Paint::Clip {
                bounds,
                radius: 0.0,
                children,
            });
            let paint = effect.paint(paint);
            self.motion.capture(id, node.parent(), &paint);
            return Ok(paint);
        }
        for &child in node.children() {
            paint.extend(self.visit(child, bounds.origin, clip)?);
        }
        let paint = effect.paint(paint);
        self.motion.capture(id, node.parent(), &paint);
        Ok(paint)
    }

    fn leaf(
        &mut self,
        id: NodeId,
        widget: &Widget,
        content: &str,
        bounds: Rect,
        padding: f32,
    ) -> Result<Vec<Paint>, Box<dyn Error>> {
        let control = !matches!(widget, Widget::Text(_));
        let input = matches!(widget, Widget::Input { .. });
        let focused = self.tree.focus == Some(id);
        let active = self.tree.pressed == Some(id);
        let inner = inset(bounds, padding + if control { INSET } else { 0.0 });
        let (mut style, weight) = resolve_style(&self.tree.typography, id, self.style)?;
        let appearance = self.tree.appearance.get(&id);
        let mut parent = Some(id);
        while let Some(node) = parent {
            if let Some(color) = self
                .tree
                .appearance
                .get(&node)
                .and_then(|style| style.color)
            {
                style.color = color;
                break;
            }
            parent = self
                .tree
                .layout
                .node(node)
                .and_then(necrosis_layout::LayoutNode::parent);
        }
        if control && !widget.enabled() {
            style.color[3] /= 2;
        }
        let mut origin = inner.origin;
        let caret = if focused && input {
            let index = caret_boundary(content, self.tree.caret);
            let x = self.fonts.single_line_caret(content, style, weight, index);
            origin.x -= (x - (inner.size.width - 1.0).max(0.0)).max(0.0);
            Some(origin.x + x)
        } else {
            None
        };
        let shown = appearance
            .and_then(|style| style.placeholder.as_deref())
            .filter(|_| input && content.is_empty());
        let mut text_style = style;
        if shown.is_some() {
            text_style.color[3] /= 2;
        }
        let wrap = matches!(widget, Widget::Text(_)).then_some(inner.size.width);
        let mut children = self
            .fonts
            .shape_weighted(shown.unwrap_or(content), text_style, weight, origin, wrap)?
            .paint;
        if let Some(x) = caret {
            children.push(Paint::Quad {
                bounds: Rect {
                    origin: Point { x, y: origin.y },
                    size: Size {
                        width: 1.0,
                        height: style.line_height,
                    },
                },
                radius: 0.0,
                color: style.color,
            });
        }

        let mut paint = Vec::new();
        let background = appearance.and_then(|style| style.background);
        let radius = appearance
            .and_then(|style| style.radius)
            .unwrap_or(if control { 6.0 } else { 0.0 });
        let mut fill = bounds;
        if control && focused && background.is_some() {
            paint.push(Paint::Quad {
                bounds,
                radius,
                color: style.color,
            });
            fill = inset(bounds, if active { 3.0 } else { 2.0 });
        }
        if control || background.is_some() {
            let color = if focused {
                [46, 71, 115, 255]
            } else {
                [43, 47, 58, 255]
            };
            let color = background.unwrap_or(if active { [30, 45, 74, 255] } else { color });
            paint.push(Paint::Quad {
                bounds: fill,
                radius,
                color,
            });
        }
        paint.push(Paint::Clip {
            bounds: inner,
            radius: 0.0,
            children,
        });
        Ok(paint)
    }
}

fn intersection(left: Rect, right: Rect) -> Option<Rect> {
    let x = left.origin.x.max(right.origin.x);
    let y = left.origin.y.max(right.origin.y);
    let width = (left.origin.x + left.size.width).min(right.origin.x + right.size.width) - x;
    let height = (left.origin.y + left.size.height).min(right.origin.y + right.size.height) - y;
    (width > 0.0 && height > 0.0).then_some(Rect {
        origin: Point { x, y },
        size: Size { width, height },
    })
}

fn inset(bounds: Rect, padding: f32) -> Rect {
    Rect {
        origin: Point {
            x: bounds.origin.x + padding,
            y: bounds.origin.y + padding,
        },
        size: Size {
            width: (bounds.size.width - 2.0 * padding).max(0.0),
            height: (bounds.size.height - 2.0 * padding).max(0.0),
        },
    }
}

fn resolve_style<'a>(
    tokens: &'a std::collections::HashMap<NodeId, necrosis_infer::TextStyle>,
    id: NodeId,
    fallback: TextStyle<'a>,
) -> Result<(TextStyle<'a>, Weight), crate::TextError> {
    tokens
        .get(&id)
        .map_or(Ok((fallback, Weight::NORMAL)), |token| {
            crate::typography::resolve(token, None, fallback)
        })
}
