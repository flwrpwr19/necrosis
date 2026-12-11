#[path = "ui/golden.rs"]
mod golden;

use necrosis_layout::{Paint, Point, Rect, Size};
use necrosis_ui_gpu::OffscreenRenderer;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        origin: Point { x, y },
        size: Size { width, height },
    }
}

#[test]
fn offscreen_rounding_clips_composition_and_retention() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::default()
    });
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("headless GPU adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("offscreen test"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
        },
        None,
    ))
    .unwrap();
    let mut renderer = OffscreenRenderer::new(device, queue);
    let navy = [0, 0, 64, 255];
    let red = [255, 0, 0, 255];
    let green = [0, 255, 0, 255];
    let scene = [
        Paint::Quad {
            bounds: rect(1.0, 1.0, 26.0, 24.0),
            radius: 5.0,
            color: red,
        },
        Paint::Clip {
            bounds: rect(4.0, 4.0, 14.0, 14.0),
            radius: 0.0,
            children: vec![Paint::Clip {
                bounds: rect(8.0, 8.0, 14.0, 14.0),
                radius: 4.0,
                children: vec![Paint::Quad {
                    bounds: rect(0.0, 0.0, 32.0, 28.0),
                    radius: 0.0,
                    color: green,
                }],
            }],
        },
        Paint::Quad {
            bounds: rect(27.0, 1.0, 4.0, 4.0),
            radius: 0.0,
            color: green,
        },
    ];

    assert!(renderer.draw(64, 56, 2.0, navy, &scene).unwrap());
    assert!(!renderer.draw(64, 56, 2.0, navy, &scene).unwrap());
    let rgba = renderer.read_rgba().unwrap();
    golden::check("nested-clips", 64, 56, &rgba);
    let pixel = |x: usize, y: usize| &rgba[(64 * y + x) * 4..(64 * y + x + 1) * 4];
    assert_eq!(
        pixel(2, 2),
        navy,
        "rounded quad leaves its extreme corner clear"
    );
    assert_eq!(
        pixel(16, 16),
        red,
        "the nested rounded clip masks its corner"
    );
    assert_eq!(
        pixel(25, 25),
        green,
        "the clipped quad paints over the red quad"
    );
    assert_eq!(
        pixel(37, 25),
        red,
        "the enclosing clip limits the nested clip"
    );
    assert_eq!(pixel(58, 5), green, "a sibling draws outside closed clips");

    assert!(renderer.draw(20, 20, 1.0, navy, &[]).unwrap());
    assert_eq!(renderer.read_rgba().unwrap(), navy.repeat(400));

    verify_damage(&mut renderer);
    verify_gradient(&mut renderer);
    verify_blur(&mut renderer);
    verify_text(&mut renderer);
    verify_color_text(&mut renderer);
    verify_checked_counter(&mut renderer);
}

fn verify_damage(renderer: &mut OffscreenRenderer) {
    let red = [255, 0, 0, 255];
    let green = [0, 255, 0, 255];
    let clear = [255, 0, 255, 0];
    let mut moving = [
        Paint::Quad {
            bounds: rect(3.0, 2.0, 8.0, 8.0),
            radius: 0.0,
            color: red,
        },
        Paint::Quad {
            bounds: rect(70.0, 2.0, 8.0, 8.0),
            radius: 0.0,
            color: green,
        },
    ];
    renderer.draw(256, 128, 1.0, clear, &moving).unwrap();
    moving[0] = Paint::Quad {
        bounds: rect(133.0, 2.0, 8.0, 8.0),
        radius: 0.0,
        color: red,
    };
    assert!(renderer.draw(256, 128, 1.0, clear, &moving).unwrap());
    let rgba = renderer.read_rgba().unwrap();
    golden::check("moved-quad", 256, 128, &rgba);
    let pixel = |x: usize, y: usize| &rgba[(256 * y + x) * 4..(256 * y + x + 1) * 4];
    assert_eq!(
        pixel(4, 3),
        [0; 4],
        "the old tile clears to premultiplied transparency"
    );
    assert_eq!(pixel(71, 3), green, "the undamaged tile retains its pixels");
    assert_eq!(pixel(134, 3), red, "the moved quad appears in its new tile");
    assert!(!renderer.draw(256, 128, 1.0, clear, &moving).unwrap());
}

fn verify_gradient(renderer: &mut OffscreenRenderer) {
    let mut gradient = Paint::GradientQuad {
        bounds: rect(0.0, 0.0, 33.0, 8.0),
        radius: 0.0,
        start: Point { x: 0.5, y: 0.0 },
        end: Point { x: 32.5, y: 0.0 },
        start_color: [255, 0, 0, 255],
        end_color: [0, 0, 255, 255],
    };
    assert!(renderer
        .draw(256, 16, 2.0, [0; 4], std::slice::from_ref(&gradient))
        .unwrap());
    let rgba = renderer.read_rgba().unwrap();
    golden::check("gradient-2x", 256, 16, &rgba);
    let pixel = |x: usize| &rgba[x * 4..x * 4 + 4];
    assert_eq!(pixel(0), [255, 0, 0, 255]);
    assert_eq!(pixel(65), [0, 0, 255, 255]);
    assert!((184..=192).contains(&pixel(33)[0]));
    assert!((184..=192).contains(&pixel(33)[2]));
    assert!(!renderer
        .draw(256, 16, 2.0, [0; 4], std::slice::from_ref(&gradient))
        .unwrap());
    if let Paint::GradientQuad {
        start_color,
        end_color,
        ..
    } = &mut gradient
    {
        std::mem::swap(start_color, end_color);
    }
    assert!(renderer.draw(256, 16, 2.0, [0; 4], &[gradient]).unwrap());
    assert_eq!(&renderer.read_rgba().unwrap()[..4], [0, 0, 255, 255]);
}

fn verify_blur(renderer: &mut OffscreenRenderer) {
    let blurred = |x| Paint::BlurredQuad {
        bounds: rect(x, 12.0, 24.0, 24.0),
        radius: 4.0,
        blur: 8.0,
        color: [255; 4],
    };
    let pixel_alpha = |rgba: &[u8], x: usize| rgba[(24 * 256 + x) * 4 + 3];
    assert!(renderer
        .draw(256, 64, 1.0, [0; 4], &[blurred(66.0)])
        .unwrap());
    let rgba = renderer.read_rgba().unwrap();
    assert_eq!(pixel_alpha(&rgba, 54), 0);
    assert!((1..128).contains(&pixel_alpha(&rgba, 61)));
    assert_eq!(pixel_alpha(&rgba, 78), 255);

    assert!(renderer
        .draw(256, 64, 1.0, [0; 4], &[blurred(140.0)])
        .unwrap());
    let rgba = renderer.read_rgba().unwrap();
    golden::check("moved-blur", 256, 64, &rgba);
    assert_eq!(
        pixel_alpha(&rgba, 61),
        0,
        "the old halo is removed across the tile edge"
    );
    assert!((1..128).contains(&pixel_alpha(&rgba, 135)));
    assert_eq!(pixel_alpha(&rgba, 152), 255);
}

fn verify_text(renderer: &mut OffscreenRenderer) {
    use necrosis_ui_gpu::{TextStyle, TextSystem};

    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    let clear = [0, 0, 0, 255];
    let style = TextStyle {
        family: "Noto Sans Hebrew",
        font_size: 18.0,
        line_height: 24.0,
        color: [255, 255, 255, 255],
    };
    let draw = |renderer: &mut OffscreenRenderer, fonts: &mut TextSystem, x| {
        let shaped = fonts.shape("HH", style, Point { x, y: 3.0 }, None).unwrap();
        let paint = [Paint::Clip {
            bounds: rect(0.0, 0.0, 77.0, 32.0),
            radius: 0.0,
            children: shaped.paint,
        }];
        renderer
            .draw_with_text((256, 64), 2.0, clear, &paint, fonts)
            .unwrap()
    };
    assert!(draw(renderer, &mut fonts, 3.0));
    assert!(!draw(renderer, &mut fonts, 3.0));
    let before = renderer.read_rgba().unwrap();
    let lit = |rgba: &[u8], from, to| {
        rgba.chunks_exact(4)
            .enumerate()
            .any(|(i, rgba)| (from..to).contains(&(i % 256)) && rgba[0] > 0)
    };
    assert!(lit(&before, 6, 26));
    assert!(lit(&before, 26, 54));
    assert!(!lit(&before, 54, 256));
    assert!(draw(renderer, &mut fonts, 67.0));
    let after = renderer.read_rgba().unwrap();
    assert!(!lit(&after, 0, 134));
    assert!(lit(&after, 134, 154));
    assert!(!lit(&after, 154, 256));

    let large = fonts
        .shape(
            "H",
            TextStyle {
                font_size: 512.0,
                line_height: 540.0,
                ..style
            },
            Point::default(),
            None,
        )
        .unwrap();
    assert!(renderer
        .draw_with_text((512, 540), 1.0, clear, &large.paint, &mut fonts)
        .unwrap());
    assert!(renderer
        .read_rgba()
        .unwrap()
        .chunks_exact(4)
        .any(|rgba| rgba[0] > 0));
    assert!(draw(renderer, &mut fonts, 67.0));
    assert_eq!(renderer.read_rgba().unwrap(), after);
}

fn verify_color_text(renderer: &mut OffscreenRenderer) {
    use necrosis_ui_gpu::{TextStyle, TextSystem};

    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/necrosis-color-fixture.ttf").to_vec()],
    );
    let style = TextStyle {
        family: "Necrosis Color Fixture",
        font_size: 40.0,
        line_height: 48.0,
        color: [0, 0, 255, 128],
    };
    let shaped = fonts.shape("ABC", style, Point::default(), None).unwrap();
    let clear = [0, 0, 0, 255];
    assert!(renderer
        .draw_with_text((100, 48), 1.0, clear, &shaped.paint, &mut fonts)
        .unwrap());
    let rgba = renderer.read_rgba().unwrap();
    let pixel = |x: usize, y: usize| {
        let offset = (y * 100 + x) * 4;
        &rgba[offset..offset + 4]
    };
    let mono = pixel(10, 20);
    assert_eq!([mono[0], mono[1], mono[3]], [0, 0, 255]);
    assert!((186..=190).contains(&mono[2]));
    let red = pixel(37, 20);
    assert_eq!([red[1], red[2], red[3]], [0, 0, 255]);
    assert!((133..=140).contains(&red[0]));
    let green = pixel(48, 20);
    assert_eq!([green[0], green[2], green[3]], [0, 0, 255]);
    assert!((184..=190).contains(&green[1]));
    assert!((0..48)
        .map(|y| pixel(66, y))
        .any(|p| { (133..=140).contains(&p[0]) && p[1] == 0 && p[0] == p[2] && p[3] == 255 }));
    assert!(!renderer
        .draw_with_text((100, 48), 1.0, clear, &shaped.paint, &mut fonts)
        .unwrap());
}

fn verify_checked_counter(renderer: &mut OffscreenRenderer) {
    use necrosis_diags::FileId;
    use necrosis_resolve::{query::Database, Module};
    use necrosis_ui_gpu::{
        NativeProgram, PulseValue, TextStyle, TextSystem, WidgetEvent, WidgetKey,
    };

    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, include_str!("../../../demo/phase5-native.nc"));
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["counter"])]).unwrap();
    let program = NativeProgram::lower(&checked, "CounterView").unwrap();
    let mut view = program
        .mount([
            ("model.count", PulseValue::Int(0)),
            ("model.name", PulseValue::Text("Ada".into())),
        ])
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    let style = TextStyle {
        family: "Noto Sans Hebrew",
        font_size: 16.0,
        line_height: 24.0,
        color: [255; 4],
    };
    let viewport = Size {
        width: 300.0,
        height: 240.0,
    };
    let clear = [0, 0, 0, 255];
    let initial = view.render(viewport, &mut fonts, style).unwrap().unwrap();
    assert!(renderer
        .draw_with_text((300, 240), 1.0, clear, &initial.paint, &mut fonts)
        .unwrap());
    let first_pixels = renderer.read_rgba().unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    let updated = view.render(viewport, &mut fonts, style).unwrap().unwrap();
    assert_eq!(view.pulse("model.count"), Some(&PulseValue::Int(1)));
    assert_eq!(updated.refreshed_widgets, 1);
    assert!(renderer
        .draw_with_text((300, 240), 1.0, clear, &updated.paint, &mut fonts)
        .unwrap());
    let pixels = renderer.read_rgba().unwrap();
    // The input focus ring is below this band. Here only the source counter label changes.
    let heading_end = 300 * 49 * 4;
    assert_ne!(first_pixels[..heading_end], pixels[..heading_end]);
    assert!(view.render(viewport, &mut fonts, style).unwrap().is_none());
}
