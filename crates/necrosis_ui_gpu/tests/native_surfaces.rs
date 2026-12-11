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
