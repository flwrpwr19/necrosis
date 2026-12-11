use std::collections::HashMap;

use necrosis_layout::{LayoutEngine, LayoutMode, LayoutStyle, LayoutTree, NodeId, Point, Rect};

mod a11y;
mod interaction;

pub use a11y::{AccessibilityAction, AccessibilityNode, AccessibilityRole, AccessibilityTree};
mod paint;

#[derive(Debug)]
pub enum Widget {
    Container,
    Text(String),
    Button { label: String, enabled: bool },
    Input { value: String, enabled: bool },
}

impl Widget {
    #[must_use]
    pub fn button(label: impl Into<String>) -> Self {
        Self::Button {
            label: label.into(),
            enabled: true,
        }
    }

    #[must_use]
    pub fn input(value: impl Into<String>) -> Self {
        Self::Input {
            value: single_line(&value.into()),
            enabled: true,
        }
    }

    fn content(&self) -> Option<&str> {
        match self {
            Self::Container => None,
            Self::Text(text)
            | Self::Button { label: text, .. }
            | Self::Input { value: text, .. } => Some(text),
        }
    }

    fn enabled(&self) -> bool {
        matches!(
            self,
            Self::Button { enabled: true, .. } | Self::Input { enabled: true, .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKey {
    Tab { reverse: bool },
    Enter,
    Space,
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WidgetEvent<'a> {
    PointerDown(Point),
    PointerUp(Point),
    PointerCancel,
    Scroll { position: Point, delta_y: f32 },
    Key(WidgetKey),
    Text(&'a str),
    FocusLost,
}

#[derive(Debug, PartialEq, Eq)]
pub enum WidgetAction {
    Activate(NodeId),
    /// Commit the proposed value with `set_input` after application state accepts it.
    Edit {
        node: NodeId,
        value: String,
    },
}

/// Native widgets with stable layout IDs and controlled input values.
pub struct WidgetTree {
    layout: LayoutTree,
    widgets: HashMap<NodeId, Widget>,
    pub(crate) typography: HashMap<NodeId, necrosis_infer::TextStyle>,
    pub(crate) appearance: HashMap<NodeId, Appearance>,
    pub(crate) motion: crate::native_motion::Motion,
    input_labels: HashMap<NodeId, String>,
    engine: LayoutEngine,
    focus: Option<NodeId>,
    pressed: Option<NodeId>,
    caret: usize,
    proposed_caret: Option<usize>,
    offsets: HashMap<NodeId, f32>,
    geometry: Geometry,
}

impl WidgetTree {
    #[must_use]
    pub fn new(root: LayoutStyle) -> Self {
        let layout = LayoutTree::new(root);
        let widgets = HashMap::from([(layout.root(), Widget::Container)]);
        Self {
            layout,
            widgets,
            typography: HashMap::new(),
            appearance: HashMap::new(),
            motion: crate::native_motion::Motion::default(),
            input_labels: HashMap::new(),
            engine: LayoutEngine::default(),
            focus: None,
            pressed: None,
            caret: 0,
            proposed_caret: None,
            offsets: HashMap::new(),
            geometry: Geometry::default(),
        }
    }

    pub(crate) fn set_hidden(&mut self, node: NodeId, hidden: bool) {
        self.layout.set_hidden(node, hidden);
        if hidden {
            let within_branch = |target| {
                std::iter::successors(target, |&id| {
                    self.layout
                        .node(id)
                        .and_then(necrosis_layout::LayoutNode::parent)
                })
                .any(|id| id == node)
            };
            let clear_focus = within_branch(self.focus);
            if within_branch(self.pressed) {
                self.pressed = None;
            }
            if clear_focus {
                self.focus(None);
                self.proposed_caret = None;
            }
        }
    }

    #[must_use]
    pub fn root(&self) -> NodeId {
        self.layout.root()
    }

    /// Add a child in document order. Containers take their kind from the layout mode.
    pub fn append(
        &mut self,
        parent: NodeId,
        mut style: LayoutStyle,
        mut widget: Widget,
    ) -> Option<NodeId> {
        if !matches!(self.widgets.get(&parent), Some(Widget::Container)) {
            return None;
        }
        if !matches!(&widget, Widget::Container) {
            style.mode = LayoutMode::Leaf;
        }
        if let Widget::Input { value, .. } = &mut widget {
            *value = single_line(value);
        }
        let id = self.layout.append(parent, style)?;
        self.widgets.insert(id, widget);
        Some(id)
    }

    #[must_use]
    pub fn focused(&self) -> Option<NodeId> {
        self.focus
    }

    /// Set the accessible name of an input.
    pub fn set_input_label(&mut self, node: NodeId, label: impl Into<String>) -> Option<()> {
        if !matches!(self.widgets.get(&node), Some(Widget::Input { .. })) {
            return None;
        }
        self.input_labels.insert(node, label.into());
        Some(())
    }

    /// Update a controlled input after accepting an edit or changing application state.
    /// Commit an accepted edit before dispatching the next input event to keep its caret.
    pub fn set_input(&mut self, node: NodeId, value: impl AsRef<str>) -> Option<()> {
        let Widget::Input { value: current, .. } = self.widgets.get_mut(&node)? else {
            return None;
        };
        *current = single_line(value.as_ref());
        if self.focus == Some(node) {
            let caret = self.proposed_caret.take().unwrap_or(self.caret);
            self.caret = interaction::caret_boundary(current, caret);
        }
        Some(())
    }

    /// Update the string displayed by a text or button widget.
    pub fn set_label(&mut self, node: NodeId, label: impl Into<String>) -> Option<()> {
        match self.widgets.get_mut(&node)? {
            Widget::Text(text) | Widget::Button { label: text, .. } => *text = label.into(),
            _ => return None,
        }
        Some(())
    }

    pub fn set_enabled(&mut self, node: NodeId, enabled: bool) -> Option<()> {
        match self.widgets.get_mut(&node)? {
            Widget::Button {
                enabled: current, ..
            }
            | Widget::Input {
                enabled: current, ..
            } => {
                *current = enabled;
            }
            _ => return None,
        }
        if !enabled {
            if self.focus == Some(node) {
                self.focus = None;
                self.proposed_caret = None;
            }
            if self.pressed == Some(node) {
                self.pressed = None;
            }
        }
        Some(())
    }
}

#[derive(Default)]
struct Geometry {
    controls: Vec<(NodeId, Rect)>,
    scrolls: Vec<ScrollRegion>,
    visible: Vec<(NodeId, Rect)>,
}

struct ScrollRegion {
    node: NodeId,
    visible: Rect,
    offset: f32,
    limit: f32,
}

fn single_line(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_control() && !matches!(ch, '\u{2028}' | '\u{2029}'))
        .collect()
}

fn contains(rect: Rect, point: Point) -> bool {
    let Point { x, y } = rect.origin;
    point.x >= x && point.x < x + rect.size.width && point.y >= y && point.y < y + rect.size.height
}

#[derive(Default)]
pub(crate) struct Appearance {
    pub(crate) color: Option<[u8; 4]>,
    pub(crate) background: Option<[u8; 4]>,
    pub(crate) radius: Option<f32>,
    pub(crate) placeholder: Option<String>,
}
