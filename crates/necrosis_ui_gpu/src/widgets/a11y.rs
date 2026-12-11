use std::collections::HashSet;

use necrosis_layout::{LayoutMode, NodeId, Rect};

use super::{single_line, Widget, WidgetAction, WidgetTree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessibilityRole {
    Window,
    Group,
    ScrollView,
    StaticText,
    Button,
    TextInput,
}

#[derive(Debug, PartialEq)]
pub struct AccessibilityNode {
    pub id: NodeId,
    pub role: AccessibilityRole,
    pub children: Vec<NodeId>,
    pub label: Option<String>,
    pub value: Option<String>,
    pub disabled: bool,
    /// Clipped logical bounds in window coordinates.
    pub bounds: Option<Rect>,
}

#[derive(Debug, PartialEq)]
pub struct AccessibilityTree {
    pub root: NodeId,
    pub focus: NodeId,
    pub nodes: Vec<AccessibilityNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessibilityAction<'a> {
    Focus,
    Press,
    SetValue(&'a str),
}

impl WidgetTree {
    /// Snapshot the visible roles and current values after layout.
    #[must_use]
    pub fn accessibility(&self) -> AccessibilityTree {
        let root = self.root();
        let mut visible: HashSet<_> = self.geometry.visible.iter().map(|&(id, _)| id).collect();
        // A non-clipping group may have visible descendants even when its own
        // box is outside the viewport. Keep their ancestor chain connected.
        for &(id, _) in &self.geometry.visible {
            let mut parent = self
                .layout
                .node(id)
                .and_then(necrosis_layout::LayoutNode::parent);
            while let Some(id) = parent {
                if !visible.insert(id) {
                    break;
                }
                parent = self
                    .layout
                    .node(id)
                    .and_then(necrosis_layout::LayoutNode::parent);
            }
        }
        let bounds: std::collections::HashMap<_, _> =
            self.geometry.visible.iter().copied().collect();
        let mut stack = vec![root];
        let mut nodes = Vec::with_capacity(visible.len().max(1));
        while let Some(id) = stack.pop() {
            let Some(node) = self.layout.node(id) else {
                continue;
            };
            let (role, label, value, disabled) = match &self.widgets[&id] {
                Widget::Container if id == root => (AccessibilityRole::Window, None, None, false),
                Widget::Container if node.style().mode == LayoutMode::Scroll => {
                    (AccessibilityRole::ScrollView, None, None, false)
                }
                Widget::Container => (AccessibilityRole::Group, None, None, false),
                Widget::Text(text) => (
                    AccessibilityRole::StaticText,
                    Some(text.clone()),
                    None,
                    false,
                ),
                Widget::Button { label, enabled } => (
                    AccessibilityRole::Button,
                    Some(label.clone()),
                    None,
                    !enabled,
                ),
                Widget::Input { value, enabled } => (
                    AccessibilityRole::TextInput,
                    self.input_labels.get(&id).cloned(),
                    Some(value.clone()),
                    !enabled,
                ),
            };
            let children: Vec<_> = node
                .children()
                .iter()
                .copied()
                .filter(|child| visible.contains(child))
                .collect();
            stack.extend(children.iter().rev());
            nodes.push(AccessibilityNode {
                id,
                role,
                label,
                value,
                disabled,
                children,
                bounds: bounds.get(&id).copied(),
            });
        }
        let focus = self
            .focus
            .filter(|id| bounds.contains_key(id))
            .unwrap_or(root);
        AccessibilityTree { root, focus, nodes }
    }

    /// Route assistive actions through the same controlled widget callbacks.
    pub fn accessibility_action(
        &mut self,
        id: NodeId,
        action: AccessibilityAction<'_>,
    ) -> Option<WidgetAction> {
        let widget = self.widgets.get(&id)?;
        if !widget.enabled() || !self.geometry.controls.iter().any(|(node, _)| *node == id) {
            return None;
        }
        match (action, widget) {
            (AccessibilityAction::Focus, _) => {
                self.focus(Some(id));
                None
            }
            (AccessibilityAction::Press, Widget::Button { .. }) => Some(WidgetAction::Activate(id)),
            (AccessibilityAction::SetValue(text), Widget::Input { .. }) => {
                self.focus(Some(id));
                let value = single_line(text);
                self.proposed_caret = Some(value.len());
                Some(WidgetAction::Edit { node: id, value })
            }
            _ => None,
        }
    }
}
