use necrosis_layout::{Align, LayoutMode, LayoutStyle, Paint, Point, Size};
use necrosis_ui_gpu::{
    TextStyle, TextSystem, Widget, WidgetAction, WidgetEvent, WidgetKey, WidgetTree,
};

const VIEWPORT: Size = Size {
    width: 180.0,
    height: 100.0,
};
const STYLE: TextStyle<'_> = TextStyle {
    family: "Noto Sans Hebrew",
    font_size: 16.0,
    line_height: 24.0,
    color: [255; 4],
};

fn fonts() -> TextSystem {
    TextSystem::from_fonts(
        "en",
        [include_bytes!("fonts/noto-sans-hebrew-subset.ttf").to_vec()],
    )
}

#[test]
fn pointer_keyboard_and_grapheme_edits_use_stable_widget_ids() {
    let mut tree = WidgetTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        gap: 4.0,
        align: Align::Start,
        ..LayoutStyle::default()
    });
    let root = tree.root();
    let button = tree
        .append(root, LayoutStyle::default(), Widget::button("Apply"))
        .unwrap();
    let input = tree
        .append(root, LayoutStyle::default(), Widget::input("ae\u{301}"))
        .unwrap();
    let mut fonts = fonts();
    let before = tree.frame(VIEWPORT, &mut fonts, STYLE).unwrap();
    let point = Point { x: 4.0, y: 4.0 };
    tree.handle(WidgetEvent::PointerDown(point));
    assert_eq!(tree.focused(), Some(button));
    assert_ne!(tree.frame(VIEWPORT, &mut fonts, STYLE).unwrap(), before);
    assert_eq!(
        tree.handle(WidgetEvent::PointerUp(point)),
        Some(WidgetAction::Activate(button))
    );
    tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
    assert_eq!(tree.focused(), Some(input));
    let Some(WidgetAction::Edit { node, value }) =
        tree.handle(WidgetEvent::Key(WidgetKey::Backspace))
    else {
        panic!("expected an edit");
    };
    assert_eq!((node, value.as_str()), (input, "a"));
    tree.set_input(input, value).unwrap();
    assert_eq!(
        tree.handle(WidgetEvent::Text("b\nc")),
        Some(WidgetAction::Edit {
            node: input,
            value: "abc".into()
        })
    );
    tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: true }));
    assert_eq!(
        tree.handle(WidgetEvent::Key(WidgetKey::Enter)),
        Some(WidgetAction::Activate(button))
    );
}

#[test]
fn scroll_clips_pointer_targets_and_reveals_lower_widgets() {
    let mut tree = WidgetTree::new(LayoutStyle {
        mode: LayoutMode::Scroll,
        height: Some(45.0),
        ..LayoutStyle::default()
    });
    let root = tree.root();
    let first = tree
        .append(
            root,
            LayoutStyle {
                height: Some(45.0),
                ..LayoutStyle::default()
            },
            Widget::button("One"),
        )
        .unwrap();
    let second = tree
        .append(
            root,
            LayoutStyle {
                height: Some(45.0),
                ..LayoutStyle::default()
            },
            Widget::button("Two"),
        )
        .unwrap();
    let mut fonts = fonts();
    let paint = tree.frame(VIEWPORT, &mut fonts, STYLE).unwrap();
    assert!(matches!(paint.as_slice(), [Paint::Clip { .. }]));
    let outside = Point { x: 4.0, y: 60.0 };
    tree.handle(WidgetEvent::PointerDown(outside));
    assert_eq!(tree.handle(WidgetEvent::PointerUp(outside)), None);
    let inside = Point { x: 4.0, y: 4.0 };
    tree.handle(WidgetEvent::PointerDown(inside));
    assert_eq!(
        tree.handle(WidgetEvent::PointerUp(inside)),
        Some(WidgetAction::Activate(first))
    );
    tree.handle(WidgetEvent::Scroll {
        position: inside,
        delta_y: 500.0,
    });
    assert_ne!(tree.frame(VIEWPORT, &mut fonts, STYLE).unwrap(), paint);
    tree.handle(WidgetEvent::PointerDown(inside));
    assert_eq!(
        tree.handle(WidgetEvent::PointerUp(inside)),
        Some(WidgetAction::Activate(second))
    );
}

#[test]
fn overlay_uses_paint_order_and_disabled_controls_block_click_through() {
    let mut tree = WidgetTree::new(LayoutStyle {
        mode: LayoutMode::Overlay,
        ..LayoutStyle::default()
    });
    let root = tree.root();
    let style = LayoutStyle {
        width: Some(80.0),
        height: Some(40.0),
        ..LayoutStyle::default()
    };
    let under = tree.append(root, style, Widget::button("Back")).unwrap();
    let over = tree.append(root, style, Widget::button("Front")).unwrap();
    let mut fonts = fonts();
    tree.frame(VIEWPORT, &mut fonts, STYLE).unwrap();
    let inside = Point { x: 4.0, y: 4.0 };
    let outside = Point { x: 100.0, y: 50.0 };
    tree.handle(WidgetEvent::PointerDown(inside));
    assert_eq!(tree.handle(WidgetEvent::PointerUp(outside)), None);
    tree.handle(WidgetEvent::PointerDown(inside));
    assert_eq!(
        tree.handle(WidgetEvent::PointerUp(inside)),
        Some(WidgetAction::Activate(over))
    );
    tree.set_enabled(over, false).unwrap();
    tree.handle(WidgetEvent::PointerDown(inside));
    assert_eq!(tree.handle(WidgetEvent::PointerUp(inside)), None);
    tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
    assert_eq!(tree.focused(), Some(under));
}

#[test]
fn grid_labels_reflow_to_the_width_assigned_by_layout() {
    use std::num::NonZeroU32;

    let mut tree = WidgetTree::new(LayoutStyle {
        mode: LayoutMode::Grid {
            columns: NonZeroU32::new(2),
            rows: None,
        },
        gap: 4.0,
        align: Align::Start,
        ..LayoutStyle::default()
    });
    let root = tree.root();
    tree.append(
        root,
        LayoutStyle::default(),
        Widget::Text("alpha beta gamma delta".into()),
    )
    .unwrap();
    let button = tree
        .append(root, LayoutStyle::default(), Widget::button("Next"))
        .unwrap();
    let paint = tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    let Paint::Clip {
        bounds, children, ..
    } = &paint[0]
    else {
        panic!("expected text clip")
    };
    assert!(bounds.size.height >= 2.0 * STYLE.line_height);
    let [Paint::GlyphRun { glyphs, .. }] = children.as_slice() else {
        panic!("expected text")
    };
    assert!(glyphs.last().unwrap().baseline.y > glyphs[0].baseline.y);
    let target = Point { x: 120.0, y: 12.0 };
    tree.handle(WidgetEvent::PointerDown(target));
    assert_eq!(
        tree.handle(WidgetEvent::PointerUp(target)),
        Some(WidgetAction::Activate(button))
    );
}

#[test]
fn a_rejected_edit_does_not_move_the_caret() {
    let mut tree = WidgetTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        ..LayoutStyle::default()
    });
    let root = tree.root();
    let input = tree
        .append(root, LayoutStyle::default(), Widget::input("ab"))
        .unwrap();
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
    tree.handle(WidgetEvent::Key(WidgetKey::Home));
    assert_eq!(
        tree.handle(WidgetEvent::Text("x")),
        Some(WidgetAction::Edit {
            node: input,
            value: "xab".into()
        })
    );
    assert_eq!(
        tree.handle(WidgetEvent::Text("y")),
        Some(WidgetAction::Edit {
            node: input,
            value: "yab".into()
        })
    );
}

#[test]
fn accessibility_exposes_labels_values_focus_and_disabled_actions() {
    use necrosis_ui_gpu::{AccessibilityAction, AccessibilityRole};

    let mut tree = WidgetTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        ..LayoutStyle::default()
    });
    let root = tree.root();
    let button = tree
        .append(root, LayoutStyle::default(), Widget::button("Submit"))
        .unwrap();
    let input = tree
        .append(root, LayoutStyle::default(), Widget::input("Ada"))
        .unwrap();
    tree.set_input_label(input, "Name").unwrap();
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.accessibility_action(input, AccessibilityAction::Focus);
    let snapshot = tree.accessibility();
    assert_eq!(snapshot.focus, input);
    assert_eq!(snapshot.nodes[0].children, [button, input]);
    let field = snapshot.nodes.iter().find(|node| node.id == input).unwrap();
    assert_eq!(field.role, AccessibilityRole::TextInput);
    assert_eq!(field.label.as_deref(), Some("Name"));
    assert_eq!(field.value.as_deref(), Some("Ada"));
    assert_eq!(
        tree.accessibility_action(input, AccessibilityAction::SetValue("Bea")),
        Some(WidgetAction::Edit {
            node: input,
            value: "Bea".into()
        })
    );
    assert_eq!(
        tree.accessibility_action(button, AccessibilityAction::Press),
        Some(WidgetAction::Activate(button))
    );
    tree.set_enabled(button, false).unwrap();
    assert_eq!(
        tree.accessibility_action(button, AccessibilityAction::Press),
        None
    );
    assert!(
        tree.accessibility()
            .nodes
            .iter()
            .find(|node| node.id == button)
            .unwrap()
            .disabled
    );
}
