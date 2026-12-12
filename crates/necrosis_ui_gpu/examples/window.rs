use std::{error::Error, sync::Arc};

use necrosis_layout::{Paint, Point, Rect, Size};
use necrosis_ui_gpu::{Presentation, WindowRenderer};
use winit::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};

fn main() -> Result<(), Box<dyn Error>> {
    let started = std::time::Instant::now();
    let trace = std::env::args().any(|arg| arg == "--trace-startup");
    let smoke = std::env::args().any(|arg| arg == "--smoke-test");
    let startup = std::env::args().any(|arg| arg == "--startup");
    let events = EventLoop::new()?;
    let event_loop_ready = started.elapsed();
    events.set_control_flow(ControlFlow::Wait);
    let window = Arc::new(
        WindowBuilder::new()
            .with_title("Necrosis renderer")
            .with_inner_size(LogicalSize::new(480, 300))
            .build(&events)?,
    );
    let window_ready = started.elapsed();
    let mut renderer = pollster::block_on(WindowRenderer::new(Arc::clone(&window)))?;
    let renderer_ready = started.elapsed();
    let paint = gradient();
    let mut first_frame = None;
    let mut resized = false;
    let mut smoke_complete = false;
    let mut startup_complete = false;
    let mut failure = None;
    events.run(|event, target| {
        if startup_complete {
            return;
        }
        let event = match event {
            Event::Resumed => WindowEvent::RedrawRequested,
            Event::WindowEvent { window_id, event } if window_id == window.id() => event,
            _ => return,
        };
        match event {
            WindowEvent::CloseRequested => target.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => match renderer.draw([23, 20, 19, 255], &paint) {
                Ok(Presentation::Retry) => window.request_redraw(),
                Ok(Presentation::Presented { .. }) if startup || trace => {
                    let submitted = started.elapsed();
                    eprintln!("Hello window ready");
                    if trace {
                        eprintln!(
                            "event_loop={:?} window={:?} renderer={:?} first_draw_and_event_dispatch={:?} main_to_submission={:?}",
                            event_loop_ready,
                            window_ready - event_loop_ready,
                            renderer_ready - window_ready,
                            submitted - renderer_ready,
                            submitted,
                        );
                    }
                    startup_complete = true;
                    target.exit();
                }
                Ok(Presentation::Presented { repainted }) if smoke => {
                    let size = window.inner_size();
                    if let Some(initial) = first_frame {
                        if resized {
                            if size != initial && repainted {
                                println!("Presented, reused, and resized the retained frame");
                                smoke_complete = true;
                                target.exit();
                            }
                        } else if !repainted {
                            resized = true;
                            let _ = window.request_inner_size(LogicalSize::new(520, 320));
                            window.request_redraw();
                        } else if size == initial {
                            failure = Some("unchanged redraw repainted the scene".into());
                            target.exit();
                        } else {
                            first_frame = Some(size);
                            window.request_redraw();
                        }
                    } else {
                        first_frame = Some(size);
                        window.request_redraw();
                    }
                }
                Err(error) => {
                    failure = Some(error);
                    target.exit();
                }
                _ => {}
            },
            _ => {}
        }
    })?;
    if let Some(error) = failure {
        return Err(error);
    }
    if smoke && !smoke_complete {
        return Err("window closed before the presentation smoke test completed".into());
    }
    if startup && !startup_complete {
        return Err("window closed before its first submission".into());
    }
    Ok(())
}

fn gradient() -> [Paint; 1] {
    [Paint::GradientQuad {
        bounds: Rect {
            origin: Point { x: 40.0, y: 40.0 },
            size: Size {
                width: 280.0,
                height: 150.0,
            },
        },
        radius: 20.0,
        start: Point { x: 40.0, y: 40.0 },
        end: Point { x: 320.0, y: 190.0 },
        start_color: [212, 145, 84, 255],
        end_color: [97, 47, 71, 255],
    }]
}
