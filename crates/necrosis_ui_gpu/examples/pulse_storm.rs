use std::{error::Error, fmt::Write, time::Instant};

use necrosis_diags::FileId;
use necrosis_layout::Size;
use necrosis_resolve::{query::Database, Module};
use necrosis_ui_gpu::{NativeProgram, OffscreenRenderer, PulseValue, TextStyle, TextSystem};

const CELLS: usize = 10_000;
const VISIBLE: usize = 64;
const WIDTH: u16 = 480;
const HEIGHT: u16 = 300;

fn main() -> Result<(), Box<dyn Error>> {
    let gpu = std::env::args().any(|arg| arg == "--gpu");
    let dense_mount = std::env::args().any(|arg| arg == "--dense-mount");
    if gpu && dense_mount {
        return Err("--gpu and --dense-mount are separate workloads".into());
    }
    let readers = if dense_mount { CELLS } else { VISIBLE };
    let mut renderer = gpu.then(offscreen).transpose()?;
    let mut db = Database::default();
    let file = FileId(0);
    let mut source = String::from("tissue Storm {\n");
    let paths: Vec<_> = (0..CELLS)
        .map(|index| format!("model.cell{index}"))
        .collect();
    for index in 0..CELLS {
        writeln!(source, "cell{index}: pulse[int],")?;
    }
    source.push_str("}\nsurface View(model: Storm) { Grid(columns: 8, spacing: 4px) {\n");
    for path in paths.iter().take(readers) {
        writeln!(source, "Text(\"{{{path}}}\")")?;
    }
    source.push_str("} }");
    db.set_source(file, &source);
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["storm"])])
        .map_err(|report| format!("{report:?}"))?;
    let program = NativeProgram::lower(&checked, "View")?;
    let mount_start = Instant::now();
    let mut view = program.mount(
        paths
            .iter()
            .map(|path| (path.as_str(), PulseValue::Int(-1))),
    )?;
    println!(
        "mount_ms={:.3}",
        mount_start.elapsed().as_secs_f64() * 1000.0
    );
    if dense_mount {
        println!("Mounted {CELLS} pulse paths with {readers} readers");
        return Ok(());
    }
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    let viewport = Size {
        width: f32::from(WIDTH),
        height: f32::from(HEIGHT),
    };
    let style = TextStyle {
        family: "Noto Sans Hebrew",
        font_size: 16.0,
        line_height: 24.0,
        color: [255; 4],
    };
    let _ = view.render(viewport, &mut fonts, style)?;
    let mut samples = Vec::new();
    for batch in 100..155 {
        let start = Instant::now();
        for path in &paths {
            view.set_pulse(path, PulseValue::Int(batch))?;
        }
        let frame = view
            .render(viewport, &mut fonts, style)?
            .ok_or("missing dirty frame")?;
        assert_eq!(frame.refreshed_widgets, VISIBLE);
        if let Some(renderer) = &mut renderer {
            assert!(renderer.draw_with_text(
                (u32::from(WIDTH), u32::from(HEIGHT)),
                1.0,
                [0, 0, 0, 255],
                &frame.paint,
                &mut fonts
            )?);
            std::hint::black_box(renderer.read_rgba()?);
        } else {
            std::hint::black_box(frame.paint);
        }
        if batch >= 105 {
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    samples.sort_by(f64::total_cmp);
    println!("{CELLS} distinct pulse writes per frame, {VISIBLE} visible readers");
    println!(
        "{}",
        if gpu {
            "CPU layout, GPU drawing, and synchronous readback"
        } else {
            "CPU through layout and paint-list construction"
        }
    );
    println!(
        "50 samples after warmup, p50 {:.3} ms, p95 {:.3} ms",
        samples[24], samples[47]
    );
    Ok(())
}

fn offscreen() -> Result<OffscreenRenderer, Box<dyn Error>> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::default()
    });
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok_or("no headless GPU adapter")?;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("pulse storm"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
        },
        None,
    ))?;
    Ok(OffscreenRenderer::new(device, queue))
}
