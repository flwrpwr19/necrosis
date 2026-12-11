use std::sync::Arc;

use necrosis_layout::Size;
use winit::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::EventLoop,
    window::WindowBuilder,
};

use crate::{Presentation, TextStyle, TextSystem, WidgetEvent, WindowInput, WindowRenderer};

use super::{Failure, NativeSurface};

impl NativeSurface<'_> {
    /// Present this checked surface in a native window until it closes.
    ///
    /// # Errors
    ///
    /// Returns an error when window initialization, rendering, or a source callback fails.
    pub fn show(
        mut self,
        title: &str,
        mut fonts: TextSystem,
        style: TextStyle<'_>,
    ) -> Result<(), Failure> {
        let events = EventLoop::new()?;
        let window = Arc::new(
            WindowBuilder::new()
                .with_title(title)
                .with_inner_size(LogicalSize::new(480, 300))
                .build(&events)?,
        );
        let mut renderer = pollster::block_on(WindowRenderer::new(Arc::clone(&window)))?;
        let mut input = WindowInput::default();
        let mut paint = Vec::new();
        let mut failure = None;
        window.request_redraw();
        events.run(|event, target| {
            let Event::WindowEvent { window_id, event } = event else {
                return;
            };
            if window_id != window.id() {
                return;
            }
            let scale = window.scale_factor();
            let result = match event {
                WindowEvent::CloseRequested => {
                    target.exit();
                    return;
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    input.reset_pointer();
                    window.request_redraw();
                    self.dispatch(WidgetEvent::PointerCancel)
                }
                WindowEvent::RedrawRequested => {
                    let size = window.inner_size().to_logical::<f32>(scale);
                    if size.width == 0.0 || size.height == 0.0 {
                        return;
                    }
                    self.render(
                        Size {
                            width: size.width,
                            height: size.height,
                        },
                        &mut fonts,
                        style,
                    )
                    .and_then(|frame| {
                        if let Some(frame) = frame {
                            paint = frame.paint;
                        }
                        if renderer.draw_with_text([22, 24, 31, 255], &paint, &mut fonts)?
                            == Presentation::Retry
                        {
                            window.request_redraw();
                        }
                        Ok(())
                    })
                }
                _ => {
                    let Some(event) = input.event(&event, scale) else {
                        return;
                    };
                    window.request_redraw();
                    self.dispatch(event)
                }
            };
            if let Err(error) = result {
                failure = Some(error);
                target.exit();
            }
        })?;
        failure.map_or(Ok(()), Err)
    }
}
