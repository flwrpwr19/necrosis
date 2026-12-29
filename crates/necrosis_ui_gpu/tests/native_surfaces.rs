use necrosis_diags::FileId;
use necrosis_layout::Size;
use necrosis_resolve::{query::Database, Module};
use necrosis_ui_gpu::{
    AccessibilityAction, AccessibilityRole, NativeProgram, PulseValue, TextStyle, TextSystem,
    WidgetEvent, WidgetKey,
};

const VIEWPORT: Size = Size {
    width: 400.0,
    height: 300.0,
};
const STYLE: TextStyle<'_> = TextStyle {
    family: "Noto Sans Hebrew",
    font_size: 16.0,
    line_height: 24.0,
    color: [255; 4],
};

#[test]
fn checked_counter_batches_updates_and_binds_controlled_input() {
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
    let font = include_bytes!("fonts/noto-sans-hebrew-subset.ttf");
    let mut fonts = TextSystem::from_fonts("en", [font.to_vec()]);
    let first = view.render(VIEWPORT, &mut fonts, STYLE).unwrap().unwrap();
    assert!(view.render(VIEWPORT, &mut fonts, STYLE).unwrap().is_none());

    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    for _ in 0..100 {
        view.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    }
    assert_eq!(view.pulse("model.count"), Some(&PulseValue::Int(100)));
    let updated = view.render(VIEWPORT, &mut fonts, STYLE).unwrap().unwrap();
    assert_eq!(updated.refreshed_widgets, 1);
    assert_ne!(first.paint, updated.paint);
    assert!(view.render(VIEWPORT, &mut fonts, STYLE).unwrap().is_none());

    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    view.dispatch(WidgetEvent::Text("!")).unwrap();
    assert_eq!(
        view.pulse("model.name"),
        Some(&PulseValue::Text("Ada!".into()))
    );
    assert_eq!(
        view.render(VIEWPORT, &mut fonts, STYLE)
            .unwrap()
            .unwrap()
            .refreshed_widgets,
        2
    );

    let accessibility = view.accessibility();
    let field = accessibility
        .nodes
        .iter()
        .find(|node| node.role == AccessibilityRole::TextInput)
        .unwrap();
    assert_eq!(field.label.as_deref(), Some("Name"));
    assert_eq!(field.value.as_deref(), Some("Ada!"));
    assert_eq!(accessibility.focus, field.id);
    view.dispatch_accessibility(field.id, AccessibilityAction::SetValue("Grace"))
        .unwrap();
    let increment = accessibility
        .nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("Increment"))
        .unwrap();
    view.dispatch_accessibility(increment.id, AccessibilityAction::Press)
        .unwrap();
    assert_eq!(view.pulse("model.count"), Some(&PulseValue::Int(101)));
    assert_eq!(
        view.pulse("model.name"),
        Some(&PulseValue::Text("Grace".into()))
    );
}

#[test]
fn a_failed_callback_rolls_back_earlier_assignments_and_keeps_mounts_independent() {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        tissue Model { count: pulse[int], other: pulse[int], }
        surface View(model: Model) {
            Text("{model.count} {model.other}")
            Button("Commit", on_press: rite() {
                model.other = 42;
                model.count = model.count + 1;
            })
        }
    "#,
    );
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["test"])]).unwrap();
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let mut first = program
        .mount([
            ("model.count", PulseValue::Int(i64::MAX)),
            ("model.other", PulseValue::Int(0)),
        ])
        .unwrap();
    let second = program
        .mount([
            ("model.count", PulseValue::Int(10)),
            ("model.other", PulseValue::Int(0)),
        ])
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    first.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    first
        .dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    assert!(first.dispatch(WidgetEvent::Key(WidgetKey::Enter)).is_err());
    assert_eq!(first.pulse("model.other"), Some(&PulseValue::Int(0)));
    first.set_pulse("model.count", PulseValue::Int(1)).unwrap();
    first.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    assert_eq!(first.pulse("model.other"), Some(&PulseValue::Int(42)));
    assert_eq!(first.pulse("model.count"), Some(&PulseValue::Int(2)));
    assert_eq!(second.pulse("model.other"), Some(&PulseValue::Int(0)));
    assert_eq!(second.pulse("model.count"), Some(&PulseValue::Int(10)));
}

#[test]
fn repeated_child_surfaces_route_shared_and_independent_pulses() {
    let mut db = Database::default();
    let theme = FileId(0);
    let app = FileId(1);
    db.set_source(
        theme,
        r#"
        surface Action(handler: fn()) {
            Button("Increment", on_press: handler)
        }
        expose surface Counter(value: pulse[int], title: str) {
            Text("{title}: {value}")
            Action(rite() {
                if value == 0 {
                    value = 1;
                    return;
                }
                value = value + 2;
            })
        }
    "#,
    );
    db.set_source(
        app,
        r#"
        graft controls::Counter;
        tissue Model { first: pulse[int], second: pulse[int], }
        surface View(model: Model) {
            Text("Parent: {model.first}")
            Counter(model.first, "Left")
            Counter(title: "Mirror", value: model.first)
            Counter(model.second, "Right")
        }
    "#,
    );
    let checked = necrosis_check::analyze(
        &mut db,
        &[Module::new(theme, ["controls"]), Module::new(app, ["app"])],
    )
    .unwrap();
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let mut view = program
        .mount([
            ("model.first", PulseValue::Int(0)),
            ("model.second", PulseValue::Int(100)),
        ])
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    let viewport = Size {
        width: 400.0,
        height: 500.0,
    };
    view.render(viewport, &mut fonts, STYLE).unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    assert_eq!(view.pulse("model.first"), Some(&PulseValue::Int(1)));
    assert_eq!(view.pulse("model.second"), Some(&PulseValue::Int(100)));
    assert_eq!(
        view.render(viewport, &mut fonts, STYLE)
            .unwrap()
            .unwrap()
            .refreshed_widgets,
        3
    );
    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: true }))
        .unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    assert_eq!(view.pulse("model.second"), Some(&PulseValue::Int(102)));
    assert_eq!(
        view.render(viewport, &mut fonts, STYLE)
            .unwrap()
            .unwrap()
            .refreshed_widgets,
        1
    );
}

#[test]
fn replacement_preview_preserves_compatible_pulses_and_defaults_new_types() {
    let mut db = Database::default();
    let file = FileId(0);
    let modules = [Module::new(file, ["app"])];
    db.set_source(
        file,
        "surface View(count: pulse[int], name: pulse[str]) { Text(\"{count} {name}\") }",
    );
    let first = necrosis_check::analyze(&mut db, &modules).unwrap();
    let mut running = NativeProgram::lower(&first, "View")
        .unwrap()
        .mount_preview(
            [
                ("count", PulseValue::Int(4)),
                ("name", PulseValue::Text("Ada".into())),
            ],
            true,
        )
        .unwrap();
    running.set_pulse("count", PulseValue::Int(9)).unwrap();
    running
        .set_pulse("name", PulseValue::Text("Edited".into()))
        .unwrap();

    db.set_source(file, "surface View(count: pulse[int], name: pulse[bool], extra: pulse[str]) { Text(\"{count} {name} {extra}\") }");
    let next = necrosis_check::analyze(&mut db, &modules).unwrap();
    let mut staged = NativeProgram::lower(&next, "View")
        .unwrap()
        .mount_preview(
            [
                ("count", PulseValue::Int(4)),
                ("name", PulseValue::Text("Ada".into())),
            ],
            false,
        )
        .unwrap();
    let reset = staged.restore_pulses_from(&running).unwrap();
    assert_eq!(reset, ["name"]);
    assert_eq!(staged.pulse("count"), Some(&PulseValue::Int(9)));
    assert_eq!(staged.pulse("name"), Some(&PulseValue::Bool(false)));
    assert_eq!(
        staged.pulse("extra"),
        Some(&PulseValue::Text(String::new()))
    );
    assert_eq!(
        running.pulse("name"),
        Some(&PulseValue::Text("Edited".into()))
    );
}

#[test]
fn checked_motion_uses_pulse_changes_to_retarget_and_reflow() {
    use std::time::Duration;

    use necrosis_ui_gpu::MotionPreference;

    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        surface View(open: pulse[bool]) {
            Column {
                motion_layout: 240ms;
                Button("Toggle", on_press: rite() { open = !open })
                Text("Spring") {
                    motion_spring: 560ms;
                    motion_target: open;
                }
                when open {
                    Text("Revealed") { motion_keyframes: 300ms; }
                }
                Text("Tail")
            }
        }
        "#,
    );
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["motion"])]).unwrap();
    let mut view = NativeProgram::lower(&checked, "View")
        .unwrap()
        .mount([("open", PulseValue::Bool(false))])
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    let bounds = |view: &necrosis_ui_gpu::NativeSurface, label: &str| {
        view.accessibility()
            .nodes
            .into_iter()
            .find(|node| node.label.as_deref() == Some(label))
            .and_then(|node| node.bounds)
    };
    view.render_at(VIEWPORT, &mut fonts, STYLE, Duration::ZERO)
        .unwrap();
    let original_tail = bounds(&view, "Tail").unwrap();
    assert!(bounds(&view, "Revealed").is_none());
    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    view.render_at(VIEWPORT, &mut fonts, STYLE, Duration::from_millis(10))
        .unwrap();
    assert_eq!(bounds(&view, "Tail"), Some(original_tail));
    assert!(view.motion_active());
    view.render_at(VIEWPORT, &mut fonts, STYLE, Duration::from_millis(90))
        .unwrap();
    let moving = bounds(&view, "Spring").unwrap();
    assert!(moving.origin.x > 0.0);
    view.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    view.render_at(VIEWPORT, &mut fonts, STYLE, Duration::from_millis(90))
        .unwrap();
    assert_eq!(bounds(&view, "Spring"), Some(moving));
    assert!(bounds(&view, "Revealed").is_none());
    view.set_motion_preference(MotionPreference::Reduced);
    view.render_at(VIEWPORT, &mut fonts, STYLE, Duration::from_millis(90))
        .unwrap();
    assert!(!view.motion_active());
    assert_eq!(bounds(&view, "Tail"), Some(original_tail));
}

#[test]
fn closing_a_widget_branch_clears_focus_and_keeps_controlled_values() {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        surface View(open: pulse[bool], name: pulse[str]) {
            Button("Open", on_press: rite() { open = true })
            when open {
                Input(label: "Name", value: name, on_change: rite(value: str) { name = value })
            }
        }
        "#,
    );
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["branch"])]).unwrap();
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let mut view = program
        .mount([
            ("open", PulseValue::Bool(true)),
            ("name", PulseValue::Text("Ada".into())),
        ])
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    let field_id = view
        .accessibility()
        .nodes
        .iter()
        .find(|node| node.role == AccessibilityRole::TextInput)
        .unwrap()
        .id;
    view.dispatch_accessibility(field_id, AccessibilityAction::Focus)
        .unwrap();
    assert_eq!(view.accessibility().focus, field_id);

    view.set_pulse("open", PulseValue::Bool(false)).unwrap();
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    let hidden = view.accessibility();
    assert_eq!(hidden.focus, hidden.root);
    assert!(hidden.nodes.iter().all(|node| node.id != field_id));
    view.dispatch_accessibility(field_id, AccessibilityAction::SetValue("Hidden"))
        .unwrap();
    view.dispatch(WidgetEvent::Text("Hidden")).unwrap();
    assert_eq!(view.pulse("name"), Some(&PulseValue::Text("Ada".into())));

    view.set_pulse("name", PulseValue::Text("Grace".into()))
        .unwrap();
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Enter)).unwrap();
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    let restored = view.accessibility();
    let field = restored
        .nodes
        .iter()
        .find(|node| node.id == field_id)
        .unwrap();
    assert_eq!(field.value.as_deref(), Some("Grace"));
    assert_ne!(restored.focus, field_id);
}

#[test]
fn releasing_after_a_branch_reopens_does_not_activate_a_stale_press() {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        surface View(open: pulse[bool], count: pulse[int]) {
            when open {
                Button("Increment", on_press: rite() { count = count + 1 })
            }
        }
    "#,
    );
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["branch"])]).unwrap();
    let mut view = NativeProgram::lower(&checked, "View")
        .unwrap()
        .mount([
            ("open", PulseValue::Bool(true)),
            ("count", PulseValue::Int(0)),
        ])
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    let button = view
        .accessibility()
        .nodes
        .into_iter()
        .find(|node| node.role == AccessibilityRole::Button)
        .unwrap()
        .bounds
        .unwrap();
    let point = necrosis_layout::Point {
        x: button.origin.x + 1.0,
        y: button.origin.y + 1.0,
    };
    view.dispatch(WidgetEvent::PointerDown(point)).unwrap();
    for open in [false, true] {
        view.set_pulse("open", PulseValue::Bool(open)).unwrap();
        view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    }
    view.dispatch(WidgetEvent::PointerUp(point)).unwrap();
    assert_eq!(view.pulse("count"), Some(&PulseValue::Int(0)));
    view.dispatch(WidgetEvent::PointerDown(point)).unwrap();
    view.dispatch(WidgetEvent::PointerUp(point)).unwrap();
    assert_eq!(view.pulse("count"), Some(&PulseValue::Int(1)));
}

#[test]
fn native_seeds_resolve_same_named_nested_fields_by_tissue() {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        tissue Counter { value: pulse[int], }
        tissue Label { value: pulse[str], }
        tissue Model { counter: Counter, label: Label, }
        surface View(model: Model) { Text("{model.counter.value}") }
        "#,
    );
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["seeds"])]).unwrap();
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let mut view = program
        .mount([
            ("model.counter.value", PulseValue::Int(5)),
            ("model.label.value", PulseValue::Text("Ada".into())),
        ])
        .unwrap();
    assert!(program
        .mount([
            ("model.counter.value", PulseValue::Int(5)),
            ("model.label.value", PulseValue::Int(6)),
        ])
        .is_err());
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    view.set_pulse("model.label.value", PulseValue::Text("Grace".into()))
        .unwrap();
    assert!(view.render(VIEWPORT, &mut fonts, STYLE).unwrap().is_none());
    assert_eq!(
        view.pulse("model.label.value"),
        Some(&PulseValue::Text("Grace".into()))
    );
}

const SEED_SURFACE: &str = r#"
    tissue Model { count: pulse[int], ready: pulse[bool], label: pulse[str], fixed: int, }
    surface View(model: Model, extra: pulse[int]) { Text("{model.count}") }
"#;

fn check_surface(source: &str) -> necrosis_check::Analysis {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, source);
    necrosis_check::analyze(&mut db, &[Module::new(file, ["regression"])]).unwrap()
}

#[test]
fn preview_supplies_defaults_for_all_supported_pulse_kinds() {
    let checked = check_surface(SEED_SURFACE);
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let view = program.mount_preview([], true).unwrap();
    assert_eq!(view.pulse("model.count"), Some(&PulseValue::Int(0)));
    assert_eq!(view.pulse("model.ready"), Some(&PulseValue::Bool(false)));
    assert_eq!(
        view.pulse("model.label"),
        Some(&PulseValue::Text(String::new()))
    );
}

#[test]
fn explicit_preview_seeds_override_defaults_independently() {
    let checked = check_surface(SEED_SURFACE);
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let view = program
        .mount_preview(
            [
                ("model.ready", PulseValue::Bool(true)),
                ("model.label", PulseValue::Text("seed".into())),
            ],
            true,
        )
        .unwrap();
    assert_eq!(view.pulse("model.ready"), Some(&PulseValue::Bool(true)));
    assert_eq!(
        view.pulse("model.label"),
        Some(&PulseValue::Text("seed".into()))
    );
    assert_eq!(view.pulse("model.count"), Some(&PulseValue::Int(0)));
}

macro_rules! invalid_seeds {
    ($($name:ident => $mount:ident($($arg:expr),+), $message:literal;)*) => {
        $(
            #[test]
            fn $name() {
                let checked = check_surface(SEED_SURFACE);
                let program = NativeProgram::lower(&checked, "View").unwrap();
                let error = program.$mount($($arg),+).err().expect("seed should be rejected");
                assert!(error.to_string().contains($message), "{error}");
            }
        )*
    };
}

invalid_seeds! {
    strict_preview_rejects_removed_field => mount_preview([("model.old", PulseValue::Int(1))], true), "model.old";
    strict_preview_rejects_changed_payload_kind => mount_preview([("model.ready", PulseValue::Int(1))], true), "model.ready";
    lenient_preview_rejects_duplicate_explicit_seed => mount_preview([("model.old", PulseValue::Int(1)), ("model.old", PulseValue::Int(2))], false), "duplicate native pulse seed";
    explicit_mount_rejects_duplicate_valid_path => mount([("model.count", PulseValue::Int(1)), ("model.count", PulseValue::Int(2))]), "duplicate native pulse path";
    explicit_mount_rejects_unknown_root => mount([("unknown.count", PulseValue::Int(1))]), "unknown native pulse root";
    explicit_mount_rejects_an_empty_path_component => mount([("model..count", PulseValue::Int(1))]), "invalid or duplicate native pulse path";
    explicit_mount_rejects_a_nonpulse_tissue_field => mount([("model.fixed", PulseValue::Int(1))]), "no native pulse";
}

#[test]
fn lenient_preview_ignores_removed_field_and_keeps_valid_seed() {
    let checked = check_surface(SEED_SURFACE);
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let view = program
        .mount_preview(
            [
                ("model.old", PulseValue::Int(9)),
                ("model.count", PulseValue::Int(4)),
            ],
            false,
        )
        .unwrap();
    assert_eq!(view.pulse("model.old"), None);
    assert_eq!(view.pulse("model.count"), Some(&PulseValue::Int(4)));
}

#[test]
fn lenient_preview_falls_back_to_default_after_a_type_change() {
    let checked = check_surface(SEED_SURFACE);
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let view = program
        .mount_preview([("model.ready", PulseValue::Int(9))], false)
        .unwrap();
    assert_eq!(view.pulse("model.ready"), Some(&PulseValue::Bool(false)));
}

#[test]
fn top_level_pulse_rejects_wrong_kind_without_losing_its_value() {
    let checked = check_surface(SEED_SURFACE);
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let mut view = program
        .mount_preview([("extra", PulseValue::Int(8))], true)
        .unwrap();
    assert!(view.set_pulse("extra", PulseValue::Bool(true)).is_err());
    assert_eq!(view.pulse("extra"), Some(&PulseValue::Int(8)));
    view.set_pulse("extra", PulseValue::Int(9)).unwrap();
    assert_eq!(view.pulse("extra"), Some(&PulseValue::Int(9)));
}

fn run_callback(body: &str, left: i64, right: i64) -> (necrosis_ui_gpu::NativeSurface, bool) {
    let source = format!(
        r#"
        surface View(left: pulse[int], right: pulse[int], result: pulse[int], marker: pulse[int]) {{
            Button("Run", on_press: rite() {{ {body} }})
        }}
    "#
    );
    let checked = check_surface(&source);
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let mut view = program
        .mount_preview(
            [
                ("left", PulseValue::Int(left)),
                ("right", PulseValue::Int(right)),
            ],
            true,
        )
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap();
    view.dispatch(WidgetEvent::Key(WidgetKey::Tab { reverse: false }))
        .unwrap();
    let outcome = view.dispatch(WidgetEvent::Key(WidgetKey::Enter));
    if let Err(error) = &outcome {
        assert!(
            error.to_string().contains("native integer arithmetic"),
            "{error}"
        );
    }
    (view, outcome.is_ok())
}

macro_rules! callback_arithmetic_failures {
    ($($name:ident => $expr:literal, $left:expr, $right:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let body = concat!("marker = 1; result = ", $expr, ";");
                let (view, success) = run_callback(body, $left, $right);
                assert!(!success);
                assert_eq!(view.pulse("marker"), Some(&PulseValue::Int(0)));
                assert_eq!(view.pulse("result"), Some(&PulseValue::Int(0)));
            }
        )*
    };
}

callback_arithmetic_failures! {
    division_by_zero_rolls_back_callback => "left / right", 7, 0;
    remainder_by_zero_rolls_back_callback => "left % right", 7, 0;
    minimum_integer_negation_rolls_back_callback => "-left", i64::MIN, 0;
    multiplication_overflow_rolls_back_callback => "left * right", i64::MAX, 2;
    minimum_integer_divided_by_negative_one_rolls_back_callback => "left / right", i64::MIN, -1;
}

#[test]
fn bit_operators_keep_the_sign_and_use_six_bits_of_a_count() {
    for (expression, left, right, expected) in [
        ("left & right", -13, 6, 2),
        ("left | right", -13, 6, -9),
        ("left ^ right", -13, 6, -11),
        ("left << right", -13, 2, -52),
        ("left >> right", -13, 2, -4),
        ("left << right", 1, 63, i64::MIN),
        ("left << right", -13, 64, -13),
        ("left >> right", -13, 64, -13),
        ("left << right", -13, 66, -52),
        ("left >> right", -13, 66, -4),
        ("left << right", -13, -1, i64::MIN),
        ("left >> right", -13, -1, -1),
    ] {
        let (view, success) = run_callback(&format!("result = {expression};"), left, right);
        assert!(success, "{expression} with {left} and {right}");
        assert_eq!(
            view.pulse("result"),
            Some(&PulseValue::Int(expected)),
            "{expression} with {left} and {right}"
        );
    }
}

#[test]
fn false_and_skips_a_failing_right_operand() {
    let (view, success) = run_callback("if left == 0 && left / right > 0 { marker = 1; }", 1, 0);
    assert!(success);
    assert_eq!(view.pulse("marker"), Some(&PulseValue::Int(0)));
}

#[test]
fn true_or_skips_a_failing_right_operand() {
    let (view, success) = run_callback("if left == 1 || left / right > 0 { marker = 1; }", 1, 0);
    assert!(success);
    assert_eq!(view.pulse("marker"), Some(&PulseValue::Int(1)));
}

#[test]
fn callback_branches_read_staged_writes_before_commit() {
    let (view, success) = run_callback(
        "marker = left; if marker > 0 { result = marker + right; }",
        3,
        4,
    );
    assert!(success);
    assert_eq!(view.pulse("marker"), Some(&PulseValue::Int(3)));
    assert_eq!(view.pulse("result"), Some(&PulseValue::Int(7)));
}

mod frame_and_reload_boundaries {
    use super::{check_surface, NativeProgram, PulseValue, TextStyle, TextSystem, STYLE, VIEWPORT};
    use necrosis_layout::Size;
    use necrosis_ui_gpu::NativeSurface;

    fn clean_surface(check: impl FnOnce(&mut NativeSurface, &mut TextSystem)) {
        let checked = check_surface(r#"surface View(value: pulse[int]) { Text("{value}") }"#);
        let program = NativeProgram::lower(&checked, "View").unwrap();
        let mut view = program
            .mount_preview([("value", PulseValue::Int(4))], true)
            .unwrap();
        let mut fonts = TextSystem::from_fonts(
            "en",
            [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
        );
        view.render(VIEWPORT, &mut fonts, STYLE).unwrap().unwrap();
        assert!(view.render(VIEWPORT, &mut fonts, STYLE).unwrap().is_none());
        check(&mut view, &mut fonts);
    }

    macro_rules! style_changes {
        ($($name:ident => $field:ident: $value:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    clean_surface(|view, fonts| {
                        let changed = TextStyle { $field: $value, ..STYLE };
                        let frame = view.render(VIEWPORT, fonts, changed).unwrap().unwrap();
                        assert_eq!(frame.refreshed_widgets, 0);
                        assert!(view.render(VIEWPORT, fonts, changed).unwrap().is_none());
                    });
                }
            )*
        };
    }

    style_changes! {
        changing_only_font_family_invalidates_the_frame => family: "sans-serif";
        changing_only_font_size_invalidates_the_frame => font_size: 18.0;
        changing_only_line_height_invalidates_the_frame => line_height: 32.0;
        changing_only_color_invalidates_the_frame => color: [0, 0, 0, 255];
    }

    #[test]
    fn width_only_resize_produces_new_geometry_without_refreshing_bindings() {
        clean_surface(|view, fonts| {
            let resized = Size {
                width: 240.0,
                ..VIEWPORT
            };
            let frame = view.render(resized, fonts, STYLE).unwrap().unwrap();
            assert_eq!(frame.refreshed_widgets, 0);
            assert_eq!(view.accessibility().nodes[0].bounds.unwrap().size, resized);
        });
    }

    #[test]
    fn height_only_resize_produces_new_geometry_without_refreshing_bindings() {
        clean_surface(|view, fonts| {
            let resized = Size {
                height: 200.0,
                ..VIEWPORT
            };
            let frame = view.render(resized, fonts, STYLE).unwrap().unwrap();
            assert_eq!(frame.refreshed_widgets, 0);
            assert_eq!(view.accessibility().nodes[0].bounds.unwrap().size, resized);
        });
    }

    #[test]
    fn setting_the_current_pulse_value_leaves_the_frame_clean() {
        clean_surface(|view, fonts| {
            view.set_pulse("value", PulseValue::Int(4)).unwrap();
            assert!(view.render(VIEWPORT, fonts, STYLE).unwrap().is_none());
        });
    }

    #[test]
    fn setting_an_unknown_path_leaves_live_values_and_geometry_clean() {
        clean_surface(|view, fonts| {
            assert!(view.set_pulse("missing", PulseValue::Int(9)).is_err());
            assert_eq!(view.pulse("value"), Some(&PulseValue::Int(4)));
            assert!(view.render(VIEWPORT, fonts, STYLE).unwrap().is_none());
        });
    }

    #[test]
    fn failed_resize_does_not_commit_invalid_geometry_or_suppress_recovery() {
        clean_surface(|view, fonts| {
            let before = view.accessibility().nodes[0].bounds;
            let invalid = Size {
                width: -1.0,
                ..VIEWPORT
            };
            assert!(view.render(invalid, fonts, STYLE).is_err());
            assert_eq!(view.accessibility().nodes[0].bounds, before);
            let repaired = Size {
                width: 260.0,
                ..VIEWPORT
            };
            assert!(view.render(repaired, fonts, STYLE).unwrap().is_some());
            assert_eq!(view.accessibility().nodes[0].bounds.unwrap().size, repaired);
        });
    }

    fn mount(source: &str, seeds: &[(&str, PulseValue)]) -> NativeSurface {
        let checked = check_surface(source);
        let program = NativeProgram::lower(&checked, "View").unwrap();
        program.mount_preview(seeds.iter().cloned(), true).unwrap()
    }

    #[test]
    fn reload_type_changes_are_sorted_by_path_and_keep_replacement_seeds() {
        let previous = mount(
            r#"surface View(z: pulse[int], a: pulse[int]) { Text("Old") }"#,
            &[],
        );
        let mut next = mount(
            r#"surface View(z: pulse[str], a: pulse[bool]) { Text("New") }"#,
            &[
                ("a", PulseValue::Bool(true)),
                ("z", PulseValue::Text("seed".into())),
            ],
        );
        assert_eq!(next.restore_pulses_from(&previous).unwrap(), ["a", "z"]);
        assert_eq!(next.pulse("a"), Some(&PulseValue::Bool(true)));
        assert_eq!(next.pulse("z"), Some(&PulseValue::Text("seed".into())));
    }

    #[test]
    fn reload_ignores_removed_paths_and_leaves_new_explicit_seeds_intact() {
        let previous = mount(
            r#"surface View(old: pulse[int]) { Text("Old") }"#,
            &[("old", PulseValue::Int(7))],
        );
        let mut next = mount(
            r#"surface View(new: pulse[int]) { Text("New") }"#,
            &[("new", PulseValue::Int(9))],
        );
        assert!(next.restore_pulses_from(&previous).unwrap().is_empty());
        assert_eq!(next.pulse("old"), None);
        assert_eq!(next.pulse("new"), Some(&PulseValue::Int(9)));
    }

    #[test]
    fn reloaded_text_pulse_is_owned_independently_of_the_previous_surface() {
        let source = r#"surface View(value: pulse[str]) { Text("{value}") }"#;
        let mut previous = mount(source, &[("value", PulseValue::Text("live".into()))]);
        let mut next = mount(source, &[]);
        assert!(next.restore_pulses_from(&previous).unwrap().is_empty());
        previous
            .set_pulse("value", PulseValue::Text("changed".into()))
            .unwrap();
        assert_eq!(next.pulse("value"), Some(&PulseValue::Text("live".into())));
    }
}

mod checked_accessibility {
    use necrosis_layout::NodeId;
    use necrosis_ui_gpu::{AccessibilityNode, NativeSurface};

    use super::*;

    const SOURCE: &str = r#"
        surface View(title: pulse[str], action_label: pulse[str], name: pulse[str],
                     count: pulse[int], locked: pulse[bool], open: pulse[bool]) {
            Column {
                Input(label: title, value: name, disabled: locked, on_change: rite(value: str) {
                    if count >= 0 { name = value; }
                })
                Input(label: "Mirror", value: name)
                Button(action_label, disabled: locked, on_press: rite() {
                    name = "Pressed";
                    count = count + 1;
                })
                when open {
                    Button("Reset", on_press: rite() { count = 0; })
                }
                Text("Count: {count}")
            }
        }
    "#;

    struct View {
        surface: NativeSurface,
        fonts: TextSystem,
    }

    impl View {
        fn new() -> Self {
            let surface = NativeProgram::lower(&check_surface(SOURCE), "View")
                .unwrap()
                .mount([
                    ("title", PulseValue::Text("Name".into())),
                    ("action_label", PulseValue::Text("Increment".into())),
                    ("name", PulseValue::Text("Ada".into())),
                    ("count", PulseValue::Int(1)),
                    ("locked", PulseValue::Bool(false)),
                    ("open", PulseValue::Bool(true)),
                ])
                .unwrap();
            let mut view = Self {
                surface,
                fonts: TextSystem::from_fonts(
                    "en",
                    [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
                ),
            };
            view.render();
            view
        }

        fn render(&mut self) {
            assert!(self
                .surface
                .render(VIEWPORT, &mut self.fonts, STYLE)
                .unwrap()
                .is_some());
        }

        fn find(&self, label: &str) -> Option<AccessibilityNode> {
            self.surface
                .accessibility()
                .nodes
                .into_iter()
                .find(|node| node.label.as_deref() == Some(label))
        }

        fn node(&self, label: &str) -> AccessibilityNode {
            self.find(label)
                .unwrap_or_else(|| panic!("expected node labeled {label}"))
        }

        fn set(&mut self, path: &str, value: PulseValue) {
            self.surface.set_pulse(path, value).unwrap();
        }

        fn act(&mut self, id: NodeId, action: AccessibilityAction<'_>) {
            self.surface.dispatch_accessibility(id, action).unwrap();
        }
    }

    #[test]
    fn a_pulse_updates_the_inputs_accessible_name_under_the_same_id() {
        let mut view = View::new();
        let input = view.node("Name").id;
        view.set("title", PulseValue::Text("Recipient".into()));
        view.render();

        assert!(view.find("Name").is_none());
        let renamed = view.node("Recipient");
        assert_eq!(renamed.id, input);
        assert_eq!(renamed.role, AccessibilityRole::TextInput);
        assert_eq!(renamed.value.as_deref(), Some("Ada"));
    }

    #[test]
    fn a_pulse_updates_the_buttons_accessible_label_without_replacing_its_callback() {
        let mut view = View::new();
        let button = view.node("Increment").id;
        view.set("action_label", PulseValue::Text("Advance".into()));
        view.render();

        assert!(view.find("Increment").is_none());
        assert_eq!(view.node("Advance").id, button);
        view.act(button, AccessibilityAction::Press);
        assert_eq!(view.surface.pulse("count"), Some(&PulseValue::Int(2)));
    }

    #[test]
    fn disabling_a_checked_input_clears_accessibility_focus_and_rejects_edits() {
        let mut view = View::new();
        let input = view.node("Name").id;
        view.act(input, AccessibilityAction::Focus);
        view.set("locked", PulseValue::Bool(true));
        view.render();

        let snapshot = view.surface.accessibility();
        assert_eq!(snapshot.focus, snapshot.root);
        assert!(view.node("Name").disabled);
        view.act(input, AccessibilityAction::SetValue("Bea"));
        assert_eq!(
            view.surface.pulse("name"),
            Some(&PulseValue::Text("Ada".into()))
        );
    }

    #[test]
    fn an_assistive_press_cannot_run_a_disabled_buttons_checked_callback() {
        let mut view = View::new();
        view.set("locked", PulseValue::Bool(true));
        view.render();

        let button = view.node("Increment");
        assert!(button.disabled);
        view.act(button.id, AccessibilityAction::Press);
        assert_eq!(view.surface.pulse("count"), Some(&PulseValue::Int(1)));
        assert_eq!(
            view.surface.pulse("name"),
            Some(&PulseValue::Text("Ada".into()))
        );
    }

    #[test]
    fn enabling_a_checked_button_restores_its_action_on_the_original_id() {
        let mut view = View::new();
        let button = view.node("Increment").id;
        view.set("locked", PulseValue::Bool(true));
        view.render();
        view.set("locked", PulseValue::Bool(false));
        view.render();

        assert_eq!(view.node("Increment").id, button);
        assert!(!view.node("Increment").disabled);
        view.act(button, AccessibilityAction::Press);
        assert_eq!(view.surface.pulse("count"), Some(&PulseValue::Int(2)));
    }

    #[test]
    fn closing_a_branch_rejects_a_stale_assistive_button_press() {
        let mut view = View::new();
        let reset = view.node("Reset").id;
        view.set("open", PulseValue::Bool(false));
        view.render();

        assert!(view.find("Reset").is_none());
        view.act(reset, AccessibilityAction::Press);
        assert_eq!(view.surface.pulse("count"), Some(&PulseValue::Int(1)));
    }

    #[test]
    fn reopening_a_branch_restores_the_same_assistive_button_target() {
        let mut view = View::new();
        let reset = view.node("Reset").id;
        view.set("open", PulseValue::Bool(false));
        view.render();
        view.set("open", PulseValue::Bool(true));
        view.render();

        assert_eq!(view.node("Reset").id, reset);
        view.act(reset, AccessibilityAction::Press);
        assert_eq!(view.surface.pulse("count"), Some(&PulseValue::Int(0)));
    }

    #[test]
    fn an_assistive_press_refreshes_the_accessible_counter_text_after_render() {
        let mut view = View::new();
        let label = view.node("Count: 1").id;
        view.act(view.node("Increment").id, AccessibilityAction::Press);
        view.render();

        assert!(view.find("Count: 1").is_none());
        assert_eq!(view.node("Count: 2").id, label);
        assert_eq!(view.node("Count: 2").role, AccessibilityRole::StaticText);
    }

    #[test]
    fn a_checked_callback_can_reject_an_assistive_edit() {
        let mut view = View::new();
        view.set("count", PulseValue::Int(-1));
        view.render();

        view.act(view.node("Name").id, AccessibilityAction::SetValue("Bea"));
        assert_eq!(
            view.surface.pulse("name"),
            Some(&PulseValue::Text("Ada".into()))
        );
        assert_eq!(view.node("Name").value.as_deref(), Some("Ada"));
    }

    #[test]
    fn an_assistive_button_callback_rolls_back_all_pulses_on_error() {
        let mut view = View::new();
        view.set("count", PulseValue::Int(i64::MAX));
        view.render();

        let button = view.node("Increment").id;
        assert!(view
            .surface
            .dispatch_accessibility(button, AccessibilityAction::Press)
            .is_err());
        assert_eq!(
            view.surface.pulse("count"),
            Some(&PulseValue::Int(i64::MAX))
        );
        assert_eq!(
            view.surface.pulse("name"),
            Some(&PulseValue::Text("Ada".into()))
        );
        assert_eq!(view.node("Name").value.as_deref(), Some("Ada"));
    }

    #[test]
    fn an_assistive_edit_updates_both_inputs_that_share_a_pulse() {
        let mut view = View::new();
        let input = view.node("Name").id;
        view.act(input, AccessibilityAction::SetValue("Bea"));
        view.render();

        assert_eq!(view.node("Name").value.as_deref(), Some("Bea"));
        assert_eq!(view.node("Mirror").value.as_deref(), Some("Bea"));
        assert_eq!(view.surface.accessibility().focus, input);
    }

    #[test]
    fn a_keyboard_edit_can_follow_an_assistive_edit_without_an_intervening_frame() {
        let mut view = View::new();
        view.act(view.node("Name").id, AccessibilityAction::SetValue("Zoë"));
        view.surface.dispatch(WidgetEvent::Text("!")).unwrap();

        assert_eq!(
            view.surface.pulse("name"),
            Some(&PulseValue::Text("Zoë!".into()))
        );
    }

    #[test]
    fn assistive_edits_and_focus_are_local_to_one_mount() {
        let mut view = View::new();
        let other = View::new();
        view.act(view.node("Name").id, AccessibilityAction::SetValue("Bea"));

        assert_eq!(view.node("Name").value.as_deref(), Some("Bea"));
        assert_eq!(other.node("Name").value.as_deref(), Some("Ada"));
        let snapshot = other.surface.accessibility();
        assert_eq!(snapshot.focus, snapshot.root);
    }

    #[test]
    fn an_input_without_a_callback_cannot_write_its_controlled_pulse() {
        let mut view = View::new();
        view.act(view.node("Mirror").id, AccessibilityAction::SetValue("Bea"));
        view.render();

        assert_eq!(
            view.surface.pulse("name"),
            Some(&PulseValue::Text("Ada".into()))
        );
        assert_eq!(view.node("Mirror").value.as_deref(), Some("Ada"));
    }
}

#[test]
fn native_derived_values_refresh_transitive_readers_once() {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(
        file,
        r#"
        surface View(good: pulse[int], flagged: pulse[int]) {
            derived total: int = good + flagged;
            derived remaining: int = 10 - total;
            Text("Remaining: {remaining}")
            Text("Unchanged")
        }
    "#,
    );
    let checked = necrosis_check::analyze(&mut db, &[Module::new(file, ["test"])]).unwrap();
    let program = NativeProgram::lower(&checked, "View").unwrap();
    let mut view = program
        .mount([
            ("good", PulseValue::Int(2)),
            ("flagged", PulseValue::Int(1)),
        ])
        .unwrap();
    let mut fonts = TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    );
    view.render(VIEWPORT, &mut fonts, STYLE).unwrap().unwrap();
    let shows = |view: &necrosis_ui_gpu::NativeSurface, expected: &str| {
        view.accessibility()
            .nodes
            .iter()
            .any(|node| node.label.as_deref() == Some(expected))
    };
    assert!(shows(&view, "Remaining: 7"));
    view.set_pulse("good", PulseValue::Int(3)).unwrap();
    view.set_pulse("flagged", PulseValue::Int(2)).unwrap();
    let update = view.render(VIEWPORT, &mut fonts, STYLE).unwrap().unwrap();
    assert!(shows(&view, "Remaining: 5"));
    assert_eq!(update.refreshed_widgets, 1);
    assert!(view.render(VIEWPORT, &mut fonts, STYLE).unwrap().is_none());
}
