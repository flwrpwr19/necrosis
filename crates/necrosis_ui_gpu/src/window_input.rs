use necrosis_layout::Point;
use winit::{
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    keyboard::{Key, ModifiersState, NamedKey},
};

use crate::{WidgetEvent, WidgetKey};

fn keyboard(event: &KeyEvent, modifiers: ModifiersState) -> Option<WidgetEvent<'_>> {
    if event.state != ElementState::Pressed || modifiers.control_key() || modifiers.super_key() {
        return None;
    }
    let key = match event.logical_key.as_ref() {
        Key::Named(NamedKey::Tab) => WidgetKey::Tab {
            reverse: modifiers.shift_key(),
        },
        Key::Named(NamedKey::Enter) => WidgetKey::Enter,
        Key::Named(NamedKey::Space) | Key::Character(" ") => WidgetKey::Space,
        Key::Named(NamedKey::ArrowLeft) => WidgetKey::Left,
        Key::Named(NamedKey::ArrowRight) => WidgetKey::Right,
        Key::Named(NamedKey::Home) => WidgetKey::Home,
        Key::Named(NamedKey::End) => WidgetKey::End,
        Key::Named(NamedKey::Backspace) => WidgetKey::Backspace,
        Key::Named(NamedKey::Delete) => WidgetKey::Delete,
        Key::Named(NamedKey::Escape) => WidgetKey::Escape,
        _ => return event.text.as_deref().map(WidgetEvent::Text),
    };
    Some(WidgetEvent::Key(key))
}

#[derive(Default)]
pub struct WindowInput {
    cursor: Option<Point>,
    modifiers: ModifiersState,
}

impl WindowInput {
    /// Invalidate pointer coordinates after a resize or DPI change.
    pub fn reset_pointer(&mut self) {
        self.cursor = None;
    }

    /// Translate a winit input event from physical to logical coordinates.
    pub fn event<'a>(&mut self, event: &'a WindowEvent, scale: f64) -> Option<WidgetEvent<'a>> {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let point = position.to_logical::<f32>(scale);
                self.cursor = Some(Point {
                    x: point.x,
                    y: point.y,
                });
                None
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                Some(WidgetEvent::PointerCancel)
            }
            WindowEvent::Focused(false) => Some(WidgetEvent::FocusLost),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.cursor.map(|point| {
                if *state == ElementState::Pressed {
                    WidgetEvent::PointerDown(point)
                } else {
                    WidgetEvent::PointerUp(point)
                }
            }),
            WindowEvent::MouseWheel { delta, .. } => {
                self.cursor.map(|position| WidgetEvent::Scroll {
                    position,
                    delta_y: -match delta {
                        MouseScrollDelta::LineDelta(_, lines) => *lines * 24.0,
                        MouseScrollDelta::PixelDelta(position) => {
                            position.to_logical::<f32>(scale).y
                        }
                    },
                })
            }
            WindowEvent::ModifiersChanged(changed) => {
                self.modifiers = changed.state();
                None
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => keyboard(event, self.modifiers),
            _ => None,
        }
    }
}
