use std::{error::Error, time::Instant};

use necrosis_diags::FileId;
use necrosis_layout::Size;
use necrosis_resolve::{query::Database, Module};
use necrosis_ui_gpu::{NativeProgram, PulseValue, TextStyle, TextSystem};

fn main() -> Result<(), Box<dyn Error>> {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, include_str!("../../../demo/phase5-native.nc"));
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["counter"])])
        .map_err(|report| format!("{report:?}"))?;
    let program = NativeProgram::lower(&checked, "CounterView")?;
    let mut view = program.mount([
        ("model.count", PulseValue::Int(-1)),
        ("model.name", PulseValue::Text("Ada".into())),
    ])?;
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("../tests/fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    let viewport = Size {
        width: 480.0,
        height: 300.0,
    };
    let style = TextStyle {
        family: "Noto Sans Hebrew",
        font_size: 16.0,
        line_height: 24.0,
        color: [255; 4],
    };
    let _ = view.render(viewport, &mut fonts, style)?;
    let mut samples = Vec::new();
    for batch in 0..55 {
        let start = Instant::now();
        for write in 0..10_000 {
            view.set_pulse("model.count", PulseValue::Int(batch * 10_000 + write))?;
        }
        let frame = view
            .render(viewport, &mut fonts, style)?
            .ok_or("missing dirty frame")?;
        assert_eq!(frame.refreshed_widgets, 1);
        std::hint::black_box(frame.paint);
        if batch >= 5 {
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "10,000 writes to one pulse per frame, CPU through layout and paint-list construction"
    );
    println!(
        "50 samples after warmup, p50 {:.3} ms, p95 {:.3} ms",
        samples[24], samples[47]
    );
    Ok(())
}
