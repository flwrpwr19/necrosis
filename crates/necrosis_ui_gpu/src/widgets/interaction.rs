use necrosis_layout::{NodeId, Point};
use unicode_segmentation::UnicodeSegmentation;

use super::{contains, single_line, Widget, WidgetAction, WidgetEvent, WidgetKey, WidgetTree};

impl WidgetTree {
    /// Dispatch against the geometry of the last successful frame.
    pub fn handle(&mut self, event: WidgetEvent<'_>) -> Option<WidgetAction> {
        self.proposed_caret = None;
        match event {
            WidgetEvent::PointerDown(point) => {
                self.pressed = self.hit(point);
                self.focus(self.pressed);
            }
            WidgetEvent::PointerUp(point) => {
                let pressed = self.pressed.take();
                if pressed == self.hit(point) {
                    return pressed.and_then(|node| self.activate(node));
                }
            }
            WidgetEvent::PointerCancel => self.pressed = None,
            WidgetEvent::FocusLost => {
                self.pressed = None;
                self.focus(None);
            }
            WidgetEvent::Scroll { position, delta_y } => {
                if delta_y.is_finite() {
                    self.scroll(position, delta_y);
                }
            }
            WidgetEvent::Key(WidgetKey::Tab { reverse }) => self.tab(reverse),
            WidgetEvent::Key(WidgetKey::Escape) => self.focus(None),
            WidgetEvent::Key(key) => return self.key(key),
            WidgetEvent::Text(text) => return self.edit(None, text),
        }
        None
    }

    fn hit(&self, point: Point) -> Option<NodeId> {
        self.geometry
            .controls
            .iter()
            .rev()
            .find(|&&(_, bounds)| contains(bounds, point))
            .map(|&(id, _)| id)
            .filter(|id| self.widgets[id].enabled())
    }

    fn activate(&self, id: NodeId) -> Option<WidgetAction> {
        matches!(
            self.widgets.get(&id),
            Some(Widget::Button { enabled: true, .. })
        )
        .then_some(WidgetAction::Activate(id))
    }

    pub(super) fn focus(&mut self, next: Option<NodeId>) {
        if next != self.focus {
            self.caret = match next.and_then(|id| self.widgets.get(&id)) {
                Some(Widget::Input { value, .. }) => value.len(),
                _ => 0,
            };
            self.focus = next;
        }
    }

    fn tab(&mut self, reverse: bool) {
        let mut order = self
            .geometry
            .controls
            .iter()
            .map(|&(id, _)| id)
            .filter(|id| self.widgets[id].enabled())
            .collect::<Vec<_>>();
        if reverse {
            order.reverse();
        }
        let next = order
            .iter()
            .position(|&id| Some(id) == self.focus)
            .and_then(|index| order.get(index + 1))
            .or_else(|| order.first())
            .copied();
        self.focus(next);
    }

    fn scroll(&mut self, position: Point, delta: f32) {
        for region in self.geometry.scrolls.iter().rev() {
            if contains(region.visible, position) {
                let current = self
                    .offsets
                    .get(&region.node)
                    .copied()
                    .unwrap_or(region.offset);
                let next = (current + delta).clamp(0.0, region.limit);
                if (next - current).abs() > f32::EPSILON {
                    self.offsets.insert(region.node, next);
                    break;
                }
            }
        }
    }

    fn key(&mut self, key: WidgetKey) -> Option<WidgetAction> {
        let focused = self.focus?;
        match key {
            WidgetKey::Enter => self.activate(focused),
            WidgetKey::Space => self.activate(focused).or_else(|| self.edit(None, " ")),
            _ => self.edit(Some(key), ""),
        }
    }

    fn edit(&mut self, key: Option<WidgetKey>, text: &str) -> Option<WidgetAction> {
        let node = self.focus?;
        let Widget::Input {
            value,
            enabled: true,
        } = self.widgets.get(&node)?
        else {
            return None;
        };
        let caret = caret_boundary(value, self.caret);
        let previous = value[..caret]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(index, _)| index);
        let successor = value[caret..]
            .graphemes(true)
            .next()
            .map_or(caret, |part| caret + part.len());
        let (start, end, inserted) = match key {
            Some(WidgetKey::Left) => {
                self.caret = previous;
                return None;
            }
            Some(WidgetKey::Right) => {
                self.caret = successor;
                return None;
            }
            Some(WidgetKey::Home) => {
                self.caret = 0;
                return None;
            }
            Some(WidgetKey::End) => {
                self.caret = value.len();
                return None;
            }
            Some(WidgetKey::Backspace) => (previous, caret, String::new()),
            Some(WidgetKey::Delete) => (caret, successor, String::new()),
            None => (caret, caret, single_line(text)),
            _ => return None,
        };
        if start == end && inserted.is_empty() {
            return None;
        }
        let mut output = value.clone();
        output.replace_range(start..end, &inserted);
        let byte = start + inserted.len();
        self.proposed_caret = Some(
            output
                .grapheme_indices(true)
                .map(|(index, _)| index)
                .find(|&index| index >= byte)
                .unwrap_or(output.len()),
        );
        Some(WidgetAction::Edit {
            node,
            value: output,
        })
    }
}

pub(super) fn caret_boundary(value: &str, caret: usize) -> usize {
    if caret >= value.len() {
        value.len()
    } else {
        value
            .grapheme_indices(true)
            .map(|(index, _)| index)
            .take_while(|&index| index <= caret)
            .last()
            .unwrap_or(0)
    }
}
