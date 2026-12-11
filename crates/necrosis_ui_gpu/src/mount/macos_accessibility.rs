use std::sync::{Arc, Mutex};

use accesskit::{
    Action, ActionRequest, DefaultActionVerb, NodeBuilder, NodeClassSet, NodeId, Rect, Role, Tree,
    TreeUpdate,
};
use accesskit_winit::{ActionRequestEvent, Adapter};
use winit::{event::WindowEvent, event_loop::EventLoop, window::Window};

use crate::{AccessibilityAction, AccessibilityRole, AccessibilityTree};

use super::{Failure, NativeSurface};

pub(super) type PlatformEvent = ActionRequestEvent;

pub(super) struct Bridge {
    adapter: Adapter,
    snapshot: Arc<Mutex<Snapshot>>,
}

struct Snapshot {
    tree: AccessibilityTree,
    revision: u32,
    title: String,
}

impl Bridge {
    pub fn new(
        window: &Window,
        events: &EventLoop<PlatformEvent>,
        title: &str,
        surface: &NativeSurface,
    ) -> Self {
        let snapshot = Arc::new(Mutex::new(Snapshot {
            tree: surface.accessibility(),
            revision: 0,
            title: title.into(),
        }));
        let initial = Arc::clone(&snapshot);
        let adapter = Adapter::new(
            window,
            move || {
                initial
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .update()
            },
            events.create_proxy(),
        );
        Self { adapter, snapshot }
    }

    pub fn process(&self, window: &Window, event: &WindowEvent) {
        self.adapter.process_event(window, event);
    }

    pub fn update(&self, surface: &NativeSurface, revision: u32) {
        let tree = surface.accessibility();
        {
            let mut snapshot = self
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if snapshot.revision == revision && snapshot.tree == tree {
                return;
            }
            snapshot.tree = tree;
            snapshot.revision = revision;
        }
        self.adapter.update_if_active(|| {
            self.snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .update()
        });
    }

    pub fn handle(&self, event: &PlatformEvent, window: &Window, surface: &mut NativeSurface) {
        if event.window_id == window.id() {
            if let Err(error) = self.dispatch(&event.request, surface) {
                eprintln!("Native accessibility action failed: {error}");
            }
            window.request_redraw();
        }
    }

    fn dispatch(
        &self,
        request: &ActionRequest,
        surface: &mut NativeSurface,
    ) -> Result<(), Failure> {
        let node = {
            let snapshot = self
                .snapshot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            snapshot
                .tree
                .nodes
                .iter()
                .find(|node| snapshot.id(node.id) == request.target)
                .map(|node| node.id)
        };
        if let Some(node) = node {
            let action = match request.action {
                Action::Focus => AccessibilityAction::Focus,
                Action::Default => AccessibilityAction::Press,
                _ => return Ok(()),
            };
            surface.dispatch_accessibility(node, action)?;
        }
        Ok(())
    }
}

impl Snapshot {
    fn id(&self, id: necrosis_layout::NodeId) -> NodeId {
        // Keep the root identity when replacing a preview. A revision makes
        // assistive requests for controls from older mounts harmless.
        let key = if id == self.tree.root {
            0
        } else {
            u64::from(self.revision) << 32 | id.index() as u64
        };
        NodeId(key)
    }

    fn update(&self) -> TreeUpdate {
        let mut classes = NodeClassSet::new();
        let nodes = self
            .tree
            .nodes
            .iter()
            .map(|node| {
                let role = match node.role {
                    AccessibilityRole::Window => Role::Window,
                    AccessibilityRole::Group => Role::Group,
                    AccessibilityRole::ScrollView => Role::ScrollView,
                    AccessibilityRole::StaticText => Role::StaticText,
                    AccessibilityRole::Button => Role::Button,
                    AccessibilityRole::TextInput => Role::TextInput,
                };
                let mut builder = NodeBuilder::new(role);
                if node.id == self.tree.root {
                    builder.set_name(self.title.as_str());
                } else if let Some(label) = &node.label {
                    builder.set_name(label.as_str());
                }
                if let Some(value) = &node.value {
                    builder.set_value(value.as_str());
                }
                if let Some(bounds) = node.bounds {
                    let x = f64::from(bounds.origin.x);
                    let y = f64::from(bounds.origin.y);
                    builder.set_bounds(Rect::new(
                        x,
                        y,
                        x + f64::from(bounds.size.width),
                        y + f64::from(bounds.size.height),
                    ));
                }
                builder.set_children(
                    node.children
                        .iter()
                        .map(|&child| self.id(child))
                        .collect::<Vec<_>>(),
                );
                if node.disabled {
                    builder.set_disabled();
                } else {
                    match node.role {
                        AccessibilityRole::Button => {
                            builder.add_action(Action::Focus);
                            builder.add_action(Action::Default);
                            builder.set_default_action_verb(DefaultActionVerb::Click);
                        }
                        AccessibilityRole::TextInput => {
                            builder.add_action(Action::Focus);
                        }
                        _ => {}
                    }
                }
                (self.id(node.id), builder.build(&mut classes))
            })
            .collect();
        TreeUpdate {
            nodes,
            tree: Some(Tree::new(self.id(self.tree.root))),
            focus: self.id(self.tree.focus),
        }
    }
}
