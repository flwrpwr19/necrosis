use std::{error::Error, num::NonZeroU32, sync::Arc};

use necrosis_layout::{Align, LayoutMode, LayoutStyle, NodeId, Size};
use necrosis_ui_gpu::{
    Presentation, TextStyle, TextSystem, Widget, WidgetAction, WidgetEvent, WidgetKey, WidgetTree,
    WindowInput, WindowRenderer,
};
use winit::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::EventLoop,
    window::WindowBuilder,
};

const STYLE: TextStyle<'_> = TextStyle {
    family: "Noto Sans Hebrew",
    font_size: 16.0,
    line_height: 24.0,
    color: [240, 242, 246, 255],
};

struct Demo {
    tree: WidgetTree,
    caption: NodeId,
    count: u32,
}

impl Demo {
    fn new() -> Self {
        let mut tree = WidgetTree::new(LayoutStyle {
            mode: LayoutMode::Column,
            padding: 20.0,
            gap: 12.0,
            ..LayoutStyle::default()
        });
        let root = tree.root();
        let caption = tree
            .append(
                root,
                LayoutStyle::default(),
                Widget::Text("Native widgets".into()),
            )
            .unwrap();
        let row = tree
            .append(
                root,
                LayoutStyle {
                    mode: LayoutMode::Row,
                    gap: 8.0,
                    align: Align::Center,
                    ..LayoutStyle::default()
                },
                Widget::Container,
            )
            .unwrap();
        tree.append(row, LayoutStyle::default(), Widget::input("Sample value"))
            .unwrap();
        tree.append(row, LayoutStyle::default(), Widget::button("Apply"))
            .unwrap();
        let scroll = tree
            .append(
                root,
                LayoutStyle {
                    mode: LayoutMode::Scroll,
                    height: Some(140.0),
                    ..LayoutStyle::default()
                },
                Widget::Container,
            )
            .unwrap();
        let grid = tree
            .append(
                scroll,
                LayoutStyle {
                    mode: LayoutMode::Grid {
                        columns: NonZeroU32::new(2),
                        rows: None,
                    },
                    gap: 8.0,
                    ..LayoutStyle::default()
                },
                Widget::Container,
            )
            .unwrap();
        for index in 1..=12 {
            tree.append(
                grid,
                LayoutStyle::default(),
                Widget::button(format!("Item {index}")),
            )
            .unwrap();
        }
        Self {
            tree,
            caption,
            count: 0,
        }
    }

    fn event(&mut self, event: WidgetEvent<'_>) {
        match self.tree.handle(event) {
            Some(WidgetAction::Activate(_)) => {
                self.count = self.count.saturating_add(1);
                let _ = self
                    .tree
                    .set_label(self.caption, format!("Activated {}", self.count));
            }
            Some(WidgetAction::Edit { node, value }) => {
                let _ = self.tree.set_input(node, value);
            }
            None => {}
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let smoke = std::env::args().any(|arg| arg == "--smoke-test");
    let events = EventLoop::new()?;
    let window = Arc::new(
        WindowBuilder::new()
            .with_title("Necrosis native widgets")
            .with_inner_size(LogicalSize::new(480, 310))
            .build(&events)?,
    );
    let mut renderer = pollster::block_on(WindowRenderer::new(Arc::clone(&window)))?;
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    let mut demo = Demo::new();
    let mut input = WindowInput::default();
    let mut failure = None;
    let mut smoke_complete = false;
    window.request_redraw();
    events.run(|event, target| {
        let Event::WindowEvent { window_id, event } = event else {
            return;
        };
        if window_id != window.id() {
            return;
        }
        let scale = window.scale_factor();
        let action = match event {
            WindowEvent::CloseRequested => {
                target.exit();
                return;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                input.reset_pointer();
                demo.event(WidgetEvent::PointerCancel);
                window.request_redraw();
                return;
            }
            WindowEvent::RedrawRequested => {
                let size = window.inner_size().to_logical::<f32>(scale);
                if size.width == 0.0 || size.height == 0.0 {
                    return;
                }
                let paint = demo.tree.frame(
                    Size {
                        width: size.width,
                        height: size.height,
                    },
                    &mut fonts,
                    STYLE,
                );
                let result = paint.and_then(|paint| {
                    renderer.draw_with_text([22, 24, 31, 255], &paint, &mut fonts)
                });
                match result {
                    Ok(Presentation::Retry) => window.request_redraw(),
                    Ok(Presentation::Presented { .. }) if smoke && demo.count == 0 => {
                        demo.event(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
                        demo.event(WidgetEvent::Text("!"));
                        demo.event(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
                        demo.event(WidgetEvent::Key(WidgetKey::Enter));
                        if demo.count == 1 {
                            window.request_redraw();
                        } else {
                            failure = Some("keyboard activation did not reach the demo".into());
                            target.exit();
                        }
                    }
                    Ok(Presentation::Presented { repainted: true }) if smoke => {
                        smoke_complete = true;
                        target.exit();
                    }
                    Ok(_) => {}
                    Err(error) => {
                        failure = Some(error);
                        target.exit();
                    }
                }
                return;
            }
            _ => input.event(&event, scale),
        };
        if let Some(action) = action {
            demo.event(action);
            window.request_redraw();
        }
    })?;
    if let Some(error) = failure {
        return Err(error);
    }
    if smoke && !smoke_complete {
        return Err("window closed before the widget smoke test completed".into());
    }
    Ok(())
}
