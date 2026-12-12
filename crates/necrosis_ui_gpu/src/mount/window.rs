use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use necrosis_layout::{Paint, Size};
use winit::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};

use crate::{
    MotionPreference, Presentation, TextStyle, TextSystem, WidgetEvent, WindowInput, WindowRenderer,
};

use super::{Failure, NativeSurface};

#[cfg(target_os = "macos")]
use super::macos_accessibility::{Bridge, PlatformEvent};
#[cfg(not(target_os = "macos"))]
type PlatformEvent = ();

const BACKGROUND: [u8; 4] = [22, 24, 31, 255];
const RELOAD_POLL: Duration = Duration::from_millis(100);

struct Preview<'style> {
    surface: NativeSurface,
    fonts: TextSystem,
    style: TextStyle<'style>,
    renderer: WindowRenderer,
    paint: Vec<Paint>,
    staged: Option<NativeSurface>,
    #[cfg(target_os = "macos")]
    revision: u32,
}

impl NativeSurface {
    /// Present this checked surface in a native window until it closes.
    ///
    /// # Errors
    ///
    /// Returns an error when window initialization, rendering, or a callback fails.
    pub fn show(self, title: &str, fonts: TextSystem, style: TextStyle<'_>) -> Result<(), Failure> {
        self.open_window(title, move || Ok(fonts), style, None)
    }

    /// Present a surface and replace it as a source watcher produces checked mounts.
    /// The callback is polled on the window thread and should return promptly.
    ///
    /// # Errors
    ///
    /// Returns an error if the initial surface or the live window cannot render.
    /// Failed replacements leave the active surface available.
    pub fn show_live(
        self,
        title: &str,
        fonts: TextSystem,
        style: TextStyle<'_>,
        mut reload: impl FnMut() -> Option<Self>,
    ) -> Result<(), Failure> {
        self.open_window(title, move || Ok(fonts), style, Some(&mut reload))
    }

    /// Open a live preview and discover system fonts alongside window and GPU setup.
    ///
    /// # Errors
    /// Returns an error if font initialization or the native preview fails.
    pub fn show_live_with_system_fonts(
        self,
        title: &str,
        style: TextStyle<'_>,
        mut reload: impl FnMut() -> Option<Self>,
    ) -> Result<(), Failure> {
        thread::scope(|scope| {
            let fonts =
                thread::Builder::new().spawn_scoped(scope, TextSystem::with_system_fonts)?;
            self.open_window(
                title,
                move || {
                    fonts
                        .join()
                        .map_err(|_| "System font discovery panicked".into())
                },
                style,
                Some(&mut reload),
            )
        })
    }

    fn open_window(
        self,
        title: &str,
        fonts: impl FnOnce() -> Result<TextSystem, Failure>,
        style: TextStyle<'_>,
        mut reload: Option<&mut dyn FnMut() -> Option<Self>>,
    ) -> Result<(), Failure> {
        let events = EventLoopBuilder::<PlatformEvent>::with_user_event().build()?;
        let window = Arc::new(
            WindowBuilder::new()
                .with_title(title)
                .with_inner_size(LogicalSize::new(640, 540))
                .with_visible(!cfg!(target_os = "macos"))
                .build(&events)?,
        );
        #[cfg(target_os = "macos")]
        let bridge = Bridge::new(&window, &events, title, &self);
        window.set_visible(true);
        let mut preview = Preview::new(self, fonts, style, &window)?;
        let mut input = WindowInput::default();
        let mut failure = None;
        let mut announce_ready = reload.is_some();
        events.run(|event, target| {
            if let Event::AboutToWait = event {
                if let Some(reload) = reload.as_mut() {
                    if let Some(next) = reload() {
                        preview.staged = Some(next);
                        window.request_redraw();
                    }
                    target.set_control_flow(ControlFlow::WaitUntil(Instant::now() + RELOAD_POLL));
                }
                return;
            }
            #[cfg(target_os = "macos")]
            if let Event::UserEvent(event) = &event {
                bridge.handle(event, &window, &mut preview.surface);
                return;
            }
            let event = match event {
                Event::Resumed => WindowEvent::RedrawRequested,
                Event::WindowEvent { window_id, event } if window_id == window.id() => event,
                _ => return,
            };
            #[cfg(target_os = "macos")]
            bridge.process(&window, &event);
            let scale = window.scale_factor();
            let result = match event {
                WindowEvent::CloseRequested => {
                    target.exit();
                    return;
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    input.reset_pointer();
                    window.request_redraw();
                    preview.surface.dispatch(WidgetEvent::PointerCancel)
                }
                WindowEvent::RedrawRequested => {
                    let size = window.inner_size().to_logical::<f32>(scale);
                    if size.width == 0.0 || size.height == 0.0 {
                        return;
                    }
                    preview
                        .draw(Size {
                            width: size.width,
                            height: size.height,
                        })
                        .map(|status| {
                            #[cfg(target_os = "macos")]
                            bridge.update(&preview.surface, preview.revision);
                            if status == Presentation::Retry || preview.surface.motion_active() {
                                window.request_redraw();
                            }
                            if announce_ready && matches!(status, Presentation::Presented { .. }) {
                                eprintln!("Native preview ready");
                                announce_ready = false;
                            }
                        })
                }
                _ => {
                    let Some(event) = input.event(&event, scale) else {
                        return;
                    };
                    window.request_redraw();
                    let result = preview.surface.dispatch(event);
                    if reload.is_some() {
                        if let Err(error) = result {
                            eprintln!("Native preview callback failed: {error}");
                        }
                        Ok(())
                    } else {
                        result
                    }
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

impl<'style> Preview<'style> {
    fn new(
        mut surface: NativeSurface,
        fonts: impl FnOnce() -> Result<TextSystem, Failure>,
        style: TextStyle<'style>,
        window: &Arc<winit::window::Window>,
    ) -> Result<Self, Failure> {
        let renderer = pollster::block_on(WindowRenderer::new(Arc::clone(window)))?;
        let fonts = fonts()?;
        surface.set_motion_preference(motion_preference());
        Ok(Self {
            surface,
            fonts,
            style,
            renderer,
            paint: Vec::new(),
            staged: None,
            #[cfg(target_os = "macos")]
            revision: 0,
        })
    }

    fn draw(&mut self, viewport: Size) -> Result<Presentation, Failure> {
        if let Some(next) = self.staged.take() {
            match self.replace(next, viewport) {
                Ok(status) => return Ok(status),
                Err(error) => eprintln!("Native preview kept the previous surface: {error}"),
            }
        }
        if let Some(frame) = self.surface.render(viewport, &mut self.fonts, self.style)? {
            self.paint = frame.paint;
        }
        self.renderer
            .draw_with_text(BACKGROUND, &self.paint, &mut self.fonts)
    }

    fn replace(
        &mut self,
        mut next: NativeSurface,
        viewport: Size,
    ) -> Result<Presentation, Failure> {
        let reset = next.restore_pulses_from(&self.surface)?;
        next.set_motion_preference(self.surface.preference);
        let frame = next
            .render(viewport, &mut self.fonts, self.style)?
            .ok_or("replacement did not produce a frame")?;
        let status = self
            .renderer
            .draw_with_text(BACKGROUND, &frame.paint, &mut self.fonts)?;
        self.surface = next;
        #[cfg(target_os = "macos")]
        {
            self.revision = self.revision.wrapping_add(1);
        }
        self.paint = frame.paint;
        if !reset.is_empty() {
            eprintln!(
                "Native preview reset pulses after a type change: {}",
                reset.join(", ")
            );
        }
        eprintln!("Native preview reloaded");
        Ok(status)
    }
}

fn motion_preference() -> MotionPreference {
    if let Some(value) = std::env::var_os("NECROSIS_REDUCED_MOTION") {
        return if value == "1" {
            MotionPreference::Reduced
        } else {
            MotionPreference::Full
        };
    }
    #[cfg(target_os = "macos")]
    if std::process::Command::new("/usr/bin/defaults")
        .args(["read", "com.apple.universalaccess", "reduceMotion"])
        .output()
        .is_ok_and(|output| output.status.success() && output.stdout.starts_with(b"1"))
    {
        return MotionPreference::Reduced;
    }
    MotionPreference::Full
}
