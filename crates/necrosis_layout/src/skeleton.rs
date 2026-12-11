use std::num::NonZeroU32;

use taffy::prelude::{auto, fr, length, line};
use taffy::{geometry as geo, prelude as tf};

use crate::{
    Align, Justify, LayoutBox, LayoutMode, LayoutStyle, LayoutTree, NodeId, Point, Rect, Size,
};

const MAX_PASSES: usize = 16;
const MAX_TRACKS: u32 = 4096;

/// A resolved `when` rule. Bounds select the parent's content width, or the
/// viewport width for the root. The minimum is inclusive and the maximum is
/// exclusive. Later matching rules replace earlier ones for the same node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidthRule {
    pub node: NodeId,
    pub min_width: Option<f32>,
    pub max_width: Option<f32>,
    pub style: LayoutStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    InvalidInput,
    UnstableBreakpoints,
    Backend,
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidInput => "invalid layout dimensions or breakpoint",
            Self::UnstableBreakpoints => "layout breakpoints did not stabilize",
            Self::Backend => "layout backend rejected the tree",
        })
    }
}

impl std::error::Error for LayoutError {}

impl From<taffy::TaffyError> for LayoutError {
    fn from(_: taffy::TaffyError) -> Self {
        Self::Backend
    }
}

#[derive(Debug, Default)]
pub struct LayoutReport {
    /// Intrinsic sizing callbacks executed, including breakpoint passes.
    pub measured_leaves: usize,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Intrinsic {
    size: Size,
    min_width: Option<f32>,
}

struct Entry {
    id: tf::NodeId,
    intrinsic: Intrinsic,
    parent: Option<NodeId>,
}

/// Retained solver for a layout tree. Unchanged styles, children, and
/// intrinsic sizes keep their Taffy caches between passes.
pub struct LayoutEngine {
    solver: tf::TaffyTree<Intrinsic>,
    entries: Vec<Entry>,
    styles: Vec<LayoutStyle>,
    last_rules: Vec<WidthRule>,
    last_base: Vec<LayoutStyle>,
    last_viewport: Size,
}

impl Default for LayoutEngine {
    fn default() -> Self {
        let mut solver = tf::TaffyTree::new();
        solver.disable_rounding();
        Self {
            solver,
            entries: Vec::new(),
            styles: Vec::new(),
            last_rules: Vec::new(),
            last_base: Vec::new(),
            last_viewport: Size::default(),
        }
    }
}

impl LayoutEngine {
    /// Resolve styles and commit parent-local measurements after convergence.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid input or breakpoints that fail to converge.
    /// On error, the tree retains its last successful measurements.
    pub fn layout(
        &mut self,
        tree: &mut LayoutTree,
        viewport: Size,
        rules: &[WidthRule],
    ) -> Result<LayoutReport, LayoutError> {
        validate(tree, viewport, rules)?;
        if self.entries.len() > tree.nodes.len()
            || self
                .entries
                .iter()
                .zip(&tree.nodes)
                .any(|(entry, node)| entry.parent != node.parent())
        {
            *self = Self::default();
        }
        let base: Vec<_> = tree.nodes.iter().map(|node| *node.style()).collect();
        let mut styles = if !rules.is_empty()
            && self.last_rules == rules
            && self.last_base == base
            && self.last_viewport == viewport
        {
            // Only ruled nodes can carry an override from the preceding pass.
            let mut initial = base.clone();
            for rule in rules {
                let at = rule.node.0;
                initial[at] = self.styles[at];
            }
            initial
        } else {
            base.clone()
        };
        let mut report = LayoutReport::default();
        for _ in 0..MAX_PASSES {
            self.sync(tree, &styles, viewport)?;
            self.measure(viewport, &mut report)?;
            let next = self.resolve_rules(tree, &base, viewport, rules)?;
            if styles == next {
                let boxes = self.entries[..tree.nodes.len()]
                    .iter()
                    .map(|entry| self.solver.layout(entry.id).map(layout_box))
                    .collect::<Result<Vec<_>, _>>()?;
                for (node, measured) in tree.nodes.iter_mut().zip(boxes) {
                    node.layout = Some(measured);
                }
                self.styles = styles;
                self.last_rules = rules.to_vec();
                self.last_base = base;
                self.last_viewport = viewport;
                return Ok(report);
            }
            styles = next;
        }
        Err(LayoutError::UnstableBreakpoints)
    }

    fn sync(
        &mut self,
        tree: &LayoutTree,
        styles: &[LayoutStyle],
        viewport: Size,
    ) -> Result<(), LayoutError> {
        for (index, node) in tree.nodes.iter().enumerate() {
            let parent = node.parent().map(|id| styles[id.0].mode);
            let mut style = backend_style(&styles[index], parent, (index == 0).then_some(viewport));
            if node.is_hidden() {
                style.display = tf::Display::None;
            }
            let intrinsic = Intrinsic {
                size: node.intrinsic,
                min_width: node.intrinsic_min_width,
            };
            if let Some(entry) = self.entries.get_mut(index) {
                if self.solver.style(entry.id)? != &style {
                    self.solver.set_style(entry.id, style)?;
                }
                if entry.intrinsic != intrinsic {
                    self.solver.set_node_context(entry.id, Some(intrinsic))?;
                    entry.intrinsic = intrinsic;
                }
            } else {
                let id = self.solver.new_leaf_with_context(style, intrinsic)?;
                self.entries.push(Entry {
                    id,
                    intrinsic,
                    parent: node.parent(),
                });
            }
        }
        for (index, node) in tree.nodes.iter().enumerate() {
            let id = self.entries[index].id;
            let children: Vec<_> = node
                .children()
                .iter()
                .map(|child| self.entries[child.0].id)
                .collect();
            if self.solver.children(id)? != children {
                self.solver.set_children(id, &children)?;
            }
        }
        Ok(())
    }

    fn measure(&mut self, viewport: Size, report: &mut LayoutReport) -> Result<(), LayoutError> {
        self.solver.compute_layout_with_measure(
            self.entries[0].id,
            geo::Size {
                width: tf::AvailableSpace::Definite(viewport.width),
                height: tf::AvailableSpace::Definite(viewport.height),
            },
            |known, available, _, intrinsic, _| {
                report.measured_leaves += 1;
                let intrinsic = intrinsic.copied().unwrap_or_default();
                let width = match available.width {
                    tf::AvailableSpace::MinContent => {
                        intrinsic.min_width.unwrap_or(intrinsic.size.width)
                    }
                    _ => intrinsic.size.width,
                };
                geo::Size {
                    width: known.width.unwrap_or(width),
                    height: known.height.unwrap_or(intrinsic.size.height),
                }
            },
        )?;
        Ok(())
    }

    fn resolve_rules(
        &self,
        tree: &LayoutTree,
        base: &[LayoutStyle],
        viewport: Size,
        rules: &[WidthRule],
    ) -> Result<Vec<LayoutStyle>, LayoutError> {
        let mut next = base.to_vec();
        for rule in rules {
            let parent = tree.nodes[rule.node.0].parent();
            let width = if let Some(parent) = parent {
                let layout = self.solver.layout(self.entries[parent.0].id)?;
                (layout.size.width - layout.padding.left - layout.padding.right).max(0.0)
            } else {
                viewport.width
            };
            if rule.min_width.map_or(true, |min| width >= min)
                && rule.max_width.map_or(true, |max| width < max)
            {
                next[rule.node.0] = rule.style;
            }
        }
        Ok(next)
    }
}

fn validate(tree: &LayoutTree, viewport: Size, rules: &[WidthRule]) -> Result<(), LayoutError> {
    let length = |value: f32| value.is_finite() && value >= 0.0;
    let size = |size: Size| length(size.width) && length(size.height);
    let style = |style: &LayoutStyle| {
        [
            style.width,
            style.height,
            Some(style.padding),
            Some(style.gap),
        ]
        .into_iter()
        .flatten()
        .all(length)
            && match style.mode {
                LayoutMode::Grid { columns, rows } => [columns, rows]
                    .into_iter()
                    .flatten()
                    .all(|n| n.get() <= MAX_TRACKS),
                _ => true,
            }
    };
    if size(viewport)
        && tree.nodes.iter().all(|node| {
            style(node.style())
                && size(node.intrinsic)
                && node.intrinsic_min_width.map_or(true, length)
        })
        && rules.iter().all(|rule| {
            tree.node(rule.node).is_some()
                && [rule.min_width, rule.max_width]
                    .into_iter()
                    .flatten()
                    .all(length)
                && rule
                    .min_width
                    .zip(rule.max_width)
                    .map_or(true, |(min, max)| min < max)
                && style(&rule.style)
        })
    {
        Ok(())
    } else {
        Err(LayoutError::InvalidInput)
    }
}

fn backend_style(style: &LayoutStyle, parent: Option<LayoutMode>, root: Option<Size>) -> tf::Style {
    let mut result = tf::Style {
        size: geo::Size {
            width: style
                .width
                .or(root.map(|size| size.width))
                .map_or_else(auto, length),
            height: style
                .height
                .or(root.map(|size| size.height))
                .map_or_else(auto, length),
        },
        padding: geo::Rect {
            left: length(style.padding),
            right: length(style.padding),
            top: length(style.padding),
            bottom: length(style.padding),
        },
        gap: geo::Size {
            width: length(style.gap),
            height: length(style.gap),
        },
        align_items: Some(match style.align {
            Align::Start => tf::AlignItems::Start,
            Align::Center => tf::AlignItems::Center,
            Align::End => tf::AlignItems::End,
            Align::Baseline => tf::AlignItems::Baseline,
            Align::Stretch => tf::AlignItems::Stretch,
        }),
        justify_content: Some(match style.justify {
            Justify::Start => tf::JustifyContent::Start,
            Justify::Center => tf::JustifyContent::Center,
            Justify::End => tf::JustifyContent::End,
            Justify::SpaceBetween => tf::JustifyContent::SpaceBetween,
            Justify::SpaceAround => tf::JustifyContent::SpaceAround,
            Justify::SpaceEvenly => tf::JustifyContent::SpaceEvenly,
        }),
        ..tf::Style::default()
    };
    match style.mode {
        LayoutMode::Grid { columns, rows } => {
            result.display = tf::Display::Grid;
            result.grid_template_columns =
                vec![fr(1.0); columns.map_or(0, NonZeroU32::get) as usize];
            result.grid_template_rows = vec![fr(1.0); rows.map_or(0, NonZeroU32::get) as usize];
        }
        LayoutMode::Overlay => {
            result.display = tf::Display::Grid;
            result.grid_template_columns = vec![fr(1.0)];
            result.grid_template_rows = vec![fr(1.0)];
        }
        LayoutMode::Column | LayoutMode::Scroll => {
            result.flex_direction = tf::FlexDirection::Column;
            if style.mode == LayoutMode::Scroll {
                result.overflow.y = taffy::Overflow::Scroll;
            }
        }
        LayoutMode::Spacer => result.flex_grow = 1.0,
        LayoutMode::Leaf | LayoutMode::Row => {}
    }
    match parent {
        Some(LayoutMode::Overlay) => {
            result.grid_column = line(1);
            result.grid_row = line(1);
        }
        Some(LayoutMode::Scroll) => result.flex_shrink = 0.0,
        _ => {}
    }
    result
}

fn layout_box(layout: &taffy::Layout) -> LayoutBox {
    LayoutBox {
        bounds: Rect {
            origin: Point {
                x: layout.location.x,
                y: layout.location.y,
            },
            size: Size {
                width: layout.size.width,
                height: layout.size.height,
            },
        },
        content_size: Size {
            width: layout.content_size.width,
            height: layout.content_size.height,
        },
        first_baseline: None,
    }
}
