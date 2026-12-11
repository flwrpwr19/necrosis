//! Measures the checked native counter's repaint cadence in a FIFO window.

#[cfg(not(feature = "window"))]
fn main() {
    eprintln!("Build native_cadence with --features window");
    std::process::exit(2);
}

#[cfg(feature = "window")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    benchmark::run()
}

#[cfg(feature = "window")]
mod benchmark {
    use std::{error::Error, sync::Arc, time::Instant};

    use necrosis_diags::FileId;
    use necrosis_layout::Size;
    use necrosis_resolve::{query::Database, Module};
    use necrosis_ui_gpu::{
        NativeProgram, NativeSurface, Presentation, PulseValue, TextStyle, TextSystem,
        WindowRenderer,
    };
    use winit::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::EventLoop,
        window::{Window, WindowBuilder},
    };

    const WARMUP: u32 = 30;
    const SAMPLES: u32 = 240;
    const STYLE: TextStyle<'_> = TextStyle {
        family: "Noto Sans Hebrew",
        font_size: 16.0,
        line_height: 24.0,
        color: [240, 242, 246, 255],
    };

    pub fn run() -> Result<(), Box<dyn Error>> {
        let started = Instant::now();
        let mut db = Database::default();
        let file = FileId(0);
        db.set_source(file, include_str!("../../../demo/phase5-native.nc"));
        let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["counter"])])
            .map_err(|report| format!("{report:?}"))?;
        let program = NativeProgram::lower(&checked, "CounterView")?;
        let surface = program.mount([
            ("model.count", PulseValue::Int(-1)),
            ("model.name", PulseValue::Text("Ada".into())),
        ])?;
        let events = EventLoop::new()?;
        let window = Arc::new(
            WindowBuilder::new()
                .with_title("Necrosis native cadence benchmark")
                .with_inner_size(LogicalSize::new(480, 300))
                .build(&events)?,
        );
        let mut benchmark = Benchmark::new(surface, &window)?;
        let mut failure = None;
        window.request_redraw();
        events.run(|event, target| {
            let Event::WindowEvent { window_id, event } = event else {
                return;
            };
            if window_id != window.id() {
                return;
            }
            match event {
                WindowEvent::CloseRequested => target.exit(),
                WindowEvent::RedrawRequested => match benchmark.render(&window) {
                    Ok(Presentation::Presented { repainted: true }) => {
                        if benchmark.presented == 1 {
                            println!(
                                "first_submission_ms={:.3}",
                                started.elapsed().as_secs_f64() * 1000.0
                            );
                        }
                        if benchmark.presented == WARMUP + SAMPLES {
                            benchmark.report(&window);
                            target.exit();
                        } else {
                            window.request_redraw();
                        }
                    }
                    Ok(Presentation::Retry) => window.request_redraw(),
                    Ok(_) => {
                        failure = Some("counter did not repaint".into());
                        target.exit();
                    }
                    Err(error) => {
                        failure = Some(error);
                        target.exit();
                    }
                },
                _ => {}
            }
        })?;
        if let Some(error) = failure {
            return Err(error);
        }
        if benchmark.presented != WARMUP + SAMPLES {
            return Err("counter benchmark was interrupted".into());
        }
        Ok(())
    }

    struct Benchmark {
        surface: NativeSurface,
        renderer: WindowRenderer,
        fonts: TextSystem,
        paint: Vec<necrosis_layout::Paint>,
        presented: u32,
        frame_ms: Vec<f64>,
        interval_ms: Vec<f64>,
        last_present: Option<Instant>,
        retry: bool,
    }

    impl Benchmark {
        fn new(surface: NativeSurface, window: &Arc<Window>) -> Result<Self, Box<dyn Error>> {
            Ok(Self {
                surface,
                renderer: pollster::block_on(WindowRenderer::new(Arc::clone(window)))?,
                fonts: TextSystem::from_fonts(
                    "en",
                    [include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf").to_vec()],
                ),
                paint: Vec::new(),
                presented: 0,
                frame_ms: Vec::new(),
                interval_ms: Vec::new(),
                last_present: None,
                retry: false,
            })
        }

        fn render(&mut self, window: &Window) -> Result<Presentation, Box<dyn Error>> {
            let frame_start = Instant::now();
            if !self.retry {
                let logical = window.inner_size().to_logical::<f32>(window.scale_factor());
                let viewport = Size {
                    width: logical.width,
                    height: logical.height,
                };
                self.surface
                    .set_pulse("model.count", PulseValue::Int(i64::from(self.presented)))?;
                self.paint = self
                    .surface
                    .render(viewport, &mut self.fonts, STYLE)?
                    .ok_or("counter update did not produce paint")?
                    .paint;
            }
            // A retry can follow a successful update of the retained texture, so
            // the succeeding presentation can reuse that texture.
            let result =
                self.renderer
                    .draw_with_text([22, 24, 31, 255], &self.paint, &mut self.fonts)?;
            if let Presentation::Presented { repainted } = result {
                let repainted = repainted || self.retry;
                let end = Instant::now();
                if self.presented >= WARMUP {
                    if self.retry {
                        return Err("surface acquisition retried during measurement".into());
                    }
                    self.frame_ms.push(milliseconds(end, frame_start));
                    if let Some(previous) = self.last_present {
                        self.interval_ms.push(milliseconds(end, previous));
                    }
                }
                self.last_present = Some(end);
                self.presented += 1;
                self.retry = false;
                Ok(Presentation::Presented { repainted })
            } else {
                self.retry = result == Presentation::Retry;
                Ok(result)
            }
        }

        fn report(&mut self, window: &Window) {
            let refresh = window
                .current_monitor()
                .and_then(|monitor| monitor.refresh_rate_millihertz());
            let average_interval = self.interval_ms.iter().sum::<f64>() / f64::from(SAMPLES);
            println!("monitor_millihertz={refresh:?} warmup={WARMUP} samples={SAMPLES}");
            println!(
                "fifo_submit_fps={:.3} interval_p95_ms={:.3} frame_p95_ms={:.3}",
                1000.0 / average_interval,
                p95(&mut self.interval_ms),
                p95(&mut self.frame_ms),
            );
        }
    }

    fn p95(samples: &mut [f64]) -> f64 {
        samples.sort_by(f64::total_cmp);
        samples[(samples.len() * 95).div_ceil(100) - 1]
    }

    fn milliseconds(end: Instant, start: Instant) -> f64 {
        end.duration_since(start).as_secs_f64() * 1_000.0
    }
}
