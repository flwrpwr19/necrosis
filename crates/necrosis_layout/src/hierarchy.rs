use std::num::NonZeroU32;

use crate::{Rect, Size};

/// A stable node ID scoped to the tree that issued it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub(crate) usize);

impl NodeId {
    /// Numeric identity within the issuing tree.
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    #[default]
    Leaf,
    Spacer,
    Row,
    Column,
    Grid {
        columns: Option<NonZeroU32>,
        rows: Option<NonZeroU32>,
    },
    Scroll,
    Overlay,
}

/// Alignment of children within their container.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    Baseline,
    #[default]
    Stretch,
}

/// Distribution of free space along the main axis.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Resolved layout inputs. Lengths use logical pixels and `None` asks the
/// layout engine to determine that dimension from the available space.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LayoutStyle {
    pub mode: LayoutMode,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub padding: f32,
    pub gap: f32,
    pub align: Align,
    pub justify: Justify,
}

/// The result of measuring and positioning a node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutBox {
    /// The border box relative to its parent's origin. The root uses viewport coordinates.
    pub bounds: Rect,
    /// The measured, unclipped content extent, including overflow.
    pub content_size: Size,
    /// First text baseline measured down from the top of the border box.
    pub first_baseline: Option<f32>,
}

#[derive(Debug)]
pub struct LayoutNode {
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    style: LayoutStyle,
    hidden: bool,
    pub(crate) layout: Option<LayoutBox>,
    pub(crate) intrinsic: Size,
    pub(crate) intrinsic_min_width: Option<f32>,
}

impl LayoutNode {
    fn new(parent: Option<NodeId>, style: LayoutStyle) -> Self {
        Self {
            parent,
            children: Vec::new(),
            style,
            hidden: false,
            layout: None,
            intrinsic: Size::default(),
            intrinsic_min_width: None,
        }
    }

    #[must_use]
    pub fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    /// Children in surface order.
    #[must_use]
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    #[must_use]
    pub fn style(&self) -> &LayoutStyle {
        &self.style
    }

    #[must_use]
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// The last measurement produced by a layout pass, if any.
    #[must_use]
    pub fn layout(&self) -> Option<LayoutBox> {
        self.layout
    }
}

/// The surface hierarchy and its committed layout measurements.
#[derive(Debug)]
pub struct LayoutTree {
    pub(crate) nodes: Vec<LayoutNode>,
}

impl LayoutTree {
    #[must_use]
    pub fn new(root_style: LayoutStyle) -> Self {
        Self {
            nodes: vec![LayoutNode::new(None, root_style)],
        }
    }

    #[must_use]
    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    /// Append a child in document order. The parent must belong to this tree.
    pub fn append(&mut self, parent: NodeId, style: LayoutStyle) -> Option<NodeId> {
        let child = NodeId(self.nodes.len());
        self.nodes.get_mut(parent.0)?.children.push(child);
        self.nodes.push(LayoutNode::new(Some(parent), style));
        Some(child)
    }

    #[must_use]
    pub fn node(&self, id: NodeId) -> Option<&LayoutNode> {
        self.nodes.get(id.0)
    }

    /// Change resolved inputs before the next layout pass.
    pub fn style_mut(&mut self, id: NodeId) -> Option<&mut LayoutStyle> {
        self.nodes.get_mut(id.0).map(|node| &mut node.style)
    }

    /// Remove a node and its descendants from layout while preserving their IDs.
    pub fn set_hidden(&mut self, id: NodeId, hidden: bool) {
        if let Some(node) = self.nodes.get_mut(id.0) {
            node.hidden = hidden;
        }
    }

    /// Set a leaf's intrinsic size, as measured by the content provider.
    pub fn set_intrinsic_size(&mut self, id: NodeId, size: Size) -> Option<()> {
        self.nodes.get_mut(id.0)?.intrinsic = size;
        Some(())
    }

    /// Supply a separate minimum content width for a wrappable leaf.
    /// With `None`, the solver uses its intrinsic width for both measurements.
    pub fn set_intrinsic_min_width(&mut self, id: NodeId, width: Option<f32>) -> Option<()> {
        self.nodes.get_mut(id.0)?.intrinsic_min_width = width;
        Some(())
    }

    /// Set or clear a node's measurement during layout.
    pub fn layout_mut(&mut self, id: NodeId) -> Option<&mut Option<LayoutBox>> {
        self.nodes.get_mut(id.0).map(|node| &mut node.layout)
    }
}
