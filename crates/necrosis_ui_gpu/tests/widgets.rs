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

fn control_tree() -> WidgetTree {
    WidgetTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        ..LayoutStyle::default()
    })
}

fn append_control(tree: &mut WidgetTree, control: Widget) -> necrosis_layout::NodeId {
    tree.append(tree.root(), LayoutStyle::default(), control)
        .unwrap()
}

fn focused_input(value: &str) -> (WidgetTree, necrosis_layout::NodeId) {
    let mut tree = control_tree();
    let input = append_control(&mut tree, Widget::input(value));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
    assert_eq!(tree.focused(), Some(input));
    (tree, input)
}

const CONTROL_POINT: Point = Point { x: 4.0, y: 4.0 };

#[test]
fn pointer_cancel_disarms_control_without_blurring_it() {
    let mut tree = control_tree();
    let button = append_control(&mut tree, Widget::button("Confirm"));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.handle(WidgetEvent::PointerDown(CONTROL_POINT));
    tree.handle(WidgetEvent::PointerCancel);
    assert_eq!(tree.focused(), Some(button));
    assert_eq!(tree.handle(WidgetEvent::PointerUp(CONTROL_POINT)), None);
    assert_eq!(
        tree.handle(WidgetEvent::Key(WidgetKey::Enter)),
        Some(WidgetAction::Activate(button))
    );
}

#[test]
fn window_blur_cancels_both_pointer_capture_and_keyboard_focus() {
    let mut tree = control_tree();
    append_control(&mut tree, Widget::button("Confirm"));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.handle(WidgetEvent::PointerDown(CONTROL_POINT));
    tree.handle(WidgetEvent::FocusLost);
    assert_eq!(tree.focused(), None);
    assert_eq!(tree.handle(WidgetEvent::PointerUp(CONTROL_POINT)), None);
    assert_eq!(tree.handle(WidgetEvent::Key(WidgetKey::Enter)), None);
}

#[test]
fn dragging_from_one_button_to_another_activates_neither() {
    let mut tree = control_tree();
    append_control(&mut tree, Widget::button("First"));
    let second = append_control(&mut tree, Widget::button("Second"));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    let bounds = tree
        .accessibility()
        .nodes
        .into_iter()
        .find(|node| node.id == second)
        .unwrap()
        .bounds
        .unwrap();
    let target = Point {
        x: CONTROL_POINT.x,
        y: bounds.origin.y + 1.0,
    };
    tree.handle(WidgetEvent::PointerDown(CONTROL_POINT));
    assert_eq!(tree.handle(WidgetEvent::PointerUp(target)), None);
    tree.handle(WidgetEvent::PointerDown(target));
    assert_eq!(
        tree.handle(WidgetEvent::PointerUp(target)),
        Some(WidgetAction::Activate(second))
    );
}

#[test]
fn reverse_tab_starts_at_the_last_enabled_control_and_wraps() {
    let mut tree = control_tree();
    let first = append_control(&mut tree, Widget::button("First"));
    let second = append_control(&mut tree, Widget::button("Second"));
    let disabled = append_control(&mut tree, Widget::button("Disabled"));
    tree.set_enabled(disabled, false).unwrap();
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    for expected in [second, first, second] {
        tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: true }));
        assert_eq!(tree.focused(), Some(expected));
    }
}

#[test]
fn forward_tab_skips_static_text_and_wraps_to_the_first_control() {
    let mut tree = control_tree();
    let first = append_control(&mut tree, Widget::button("First"));
    append_control(&mut tree, Widget::Text("Static".into()));
    let second = append_control(&mut tree, Widget::input(""));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    for expected in [first, second, first] {
        tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
        assert_eq!(tree.focused(), Some(expected));
    }
}

#[test]
fn escape_clears_input_focus_for_typing_and_accessibility() {
    let (mut tree, _) = focused_input("Ada");
    tree.handle(WidgetEvent::Key(WidgetKey::Escape));
    assert_eq!(tree.accessibility().focus, tree.root());
    assert_eq!(tree.handle(WidgetEvent::Text("x")), None);
}

#[test]
fn enabling_a_button_again_does_not_restore_its_cancelled_press() {
    let mut tree = control_tree();
    let button = append_control(&mut tree, Widget::button("Confirm"));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.handle(WidgetEvent::PointerDown(CONTROL_POINT));
    tree.set_enabled(button, false).unwrap();
    assert_eq!(tree.focused(), None);
    tree.set_enabled(button, true).unwrap();
    assert_eq!(tree.handle(WidgetEvent::PointerUp(CONTROL_POINT)), None);
}

#[test]
fn space_activates_the_focused_button() {
    let mut tree = control_tree();
    let button = append_control(&mut tree, Widget::button("Confirm"));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.handle(WidgetEvent::Key(WidgetKey::Tab { reverse: false }));
    assert_eq!(
        tree.handle(WidgetEvent::Key(WidgetKey::Space)),
        Some(WidgetAction::Activate(button))
    );
}

#[test]
fn enter_keeps_single_line_input_focused_without_an_edit() {
    let (mut tree, input) = focused_input("Ada");
    assert_eq!(tree.handle(WidgetEvent::Key(WidgetKey::Enter)), None);
    assert_eq!(tree.focused(), Some(input));
    assert_eq!(
        tree.handle(WidgetEvent::Key(WidgetKey::Space)),
        Some(WidgetAction::Edit {
            node: input,
            value: "Ada ".into()
        })
    );
}

#[test]
fn delete_from_home_removes_a_complete_emoji_sequence() {
    let (mut tree, input) = focused_input("👩‍🔬X");
    tree.handle(WidgetEvent::Key(WidgetKey::Home));
    assert_eq!(
        tree.handle(WidgetEvent::Key(WidgetKey::Delete)),
        Some(WidgetAction::Edit {
            node: input,
            value: "X".into()
        })
    );
}

#[test]
fn right_arrow_steps_over_combining_marks_before_inserting() {
    let (mut tree, input) = focused_input("e\u{301}z");
    tree.handle(WidgetEvent::Key(WidgetKey::Home));
    tree.handle(WidgetEvent::Key(WidgetKey::Right));
    assert_eq!(
        tree.handle(WidgetEvent::Text("!")),
        Some(WidgetAction::Edit {
            node: input,
            value: "e\u{301}!z".into()
        })
    );
}

#[test]
fn end_moves_to_the_end_of_the_controlled_value() {
    let (mut tree, input) = focused_input("אב");
    tree.handle(WidgetEvent::Key(WidgetKey::Home));
    tree.handle(WidgetEvent::Key(WidgetKey::End));
    assert_eq!(tree.handle(WidgetEvent::Key(WidgetKey::Delete)), None);
    assert_eq!(
        tree.handle(WidgetEvent::Text("!")),
        Some(WidgetAction::Edit {
            node: input,
            value: "אב!".into()
        })
    );
}

#[test]
fn assistive_focus_requires_a_committed_widget_frame() {
    use necrosis_ui_gpu::AccessibilityAction;
    let mut tree = control_tree();
    let input = append_control(&mut tree, Widget::input("Ada"));
    tree.accessibility_action(input, AccessibilityAction::Focus);
    assert_eq!(tree.focused(), None);
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    tree.accessibility_action(input, AccessibilityAction::Focus);
    assert_eq!(tree.focused(), Some(input));
}

#[test]
fn assistive_actions_reject_controls_with_incompatible_roles() {
    use necrosis_ui_gpu::AccessibilityAction;
    let mut tree = control_tree();
    let input = append_control(&mut tree, Widget::input("Ada"));
    let button = append_control(&mut tree, Widget::button("Apply"));
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    assert_eq!(
        tree.accessibility_action(input, AccessibilityAction::Press),
        None
    );
    assert_eq!(
        tree.accessibility_action(button, AccessibilityAction::SetValue("Bad")),
        None
    );
    assert_eq!(tree.focused(), None);
}

#[test]
fn accessibility_clips_visible_bounds_and_omits_offscreen_children() {
    use necrosis_ui_gpu::AccessibilityRole;
    let mut tree = control_tree();
    let scroll = tree
        .append(
            tree.root(),
            LayoutStyle {
                height: Some(45.0),
                mode: LayoutMode::Scroll,
                ..LayoutStyle::default()
            },
            Widget::Container,
        )
        .unwrap();
    let rows: Vec<_> = ["One", "Two", "Three"]
        .into_iter()
        .map(|label| {
            tree.append(
                scroll,
                LayoutStyle {
                    height: Some(30.0),
                    ..LayoutStyle::default()
                },
                Widget::button(label),
            )
            .unwrap()
        })
        .collect();
    tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    let snapshot = tree.accessibility();
    let container = snapshot
        .nodes
        .iter()
        .find(|node| node.id == scroll)
        .unwrap();
    assert_eq!(container.role, AccessibilityRole::ScrollView);
    assert_eq!(container.children, rows[..2]);
    let partial = snapshot
        .nodes
        .iter()
        .find(|node| node.id == rows[1])
        .unwrap();
    assert_eq!(
        partial.bounds.unwrap().size.height.to_bits(),
        15.0_f32.to_bits()
    );
    assert!(snapshot.nodes.iter().all(|node| node.id != rows[2]));
}

mod accessibility_boundaries {
    use necrosis_layout::NodeId;
    use necrosis_ui_gpu::{AccessibilityAction, AccessibilityNode, AccessibilityRole};

    use super::*;

    fn node(tree: &WidgetTree, id: NodeId) -> AccessibilityNode {
        tree.accessibility()
            .nodes
            .into_iter()
            .find(|node| node.id == id)
            .unwrap()
    }

    fn frame(tree: &mut WidgetTree) {
        tree.frame(VIEWPORT, &mut fonts(), STYLE).unwrap();
    }

    #[test]
    fn before_the_first_frame_only_the_window_is_exposed() {
        let mut tree = control_tree();
        append_control(&mut tree, Widget::button("Apply"));

        let snapshot = tree.accessibility();
        assert_eq!(snapshot.root, tree.root());
        assert_eq!(snapshot.focus, tree.root());
        assert_eq!(snapshot.nodes.len(), 1);
        assert_eq!(snapshot.nodes[0].role, AccessibilityRole::Window);
        assert!(snapshot.nodes[0].children.is_empty());
        assert!(snapshot.nodes[0].bounds.is_none());
    }

    #[test]
    fn nested_groups_preserve_document_order_in_the_accessibility_tree() {
        let mut tree = control_tree();
        let group = tree
            .append(
                tree.root(),
                LayoutStyle {
                    mode: LayoutMode::Row,
                    ..LayoutStyle::default()
                },
                Widget::Container,
            )
            .unwrap();
        let child = tree
            .append(group, LayoutStyle::default(), Widget::button("A"))
            .unwrap();
        let sibling = append_control(&mut tree, Widget::button("B"));
        frame(&mut tree);

        let snapshot = tree.accessibility();
        assert_eq!(snapshot.nodes[0].children, [group, sibling]);
        assert_eq!(snapshot.nodes[1].id, group);
        assert_eq!(snapshot.nodes[1].role, AccessibilityRole::Group);
        assert_eq!(snapshot.nodes[1].children, [child]);
        assert_eq!(snapshot.nodes[2].id, child);
        assert_eq!(snapshot.nodes[3].id, sibling);
    }

    #[test]
    fn static_text_exposes_its_updated_label_under_the_same_id() {
        let mut tree = control_tree();
        let text = append_control(&mut tree, Widget::Text("Old".into()));
        frame(&mut tree);
        tree.set_label(text, "New").unwrap();
        frame(&mut tree);

        let updated = node(&tree, text);
        assert_eq!(updated.role, AccessibilityRole::StaticText);
        assert_eq!(updated.label.as_deref(), Some("New"));
        assert!(updated.value.is_none());
    }

    #[test]
    fn renaming_a_focused_button_preserves_focus() {
        let mut tree = control_tree();
        let button = append_control(&mut tree, Widget::button("Start"));
        frame(&mut tree);
        tree.accessibility_action(button, AccessibilityAction::Focus);
        tree.set_label(button, "Stop").unwrap();
        frame(&mut tree);

        assert_eq!(tree.accessibility().focus, button);
        assert_eq!(node(&tree, button).label.as_deref(), Some("Stop"));
    }

    #[test]
    fn an_unlabeled_inputs_value_is_kept_separate_from_its_name() {
        let (tree, input) = focused_input("Ada");
        let field = node(&tree, input);

        assert_eq!(field.role, AccessibilityRole::TextInput);
        assert!(field.label.is_none());
        assert_eq!(field.value.as_deref(), Some("Ada"));
    }

    #[test]
    fn changing_an_input_name_keeps_its_controlled_value() {
        let (mut tree, input) = focused_input("Ada");
        tree.set_input_label(input, "Given name").unwrap();

        let field = node(&tree, input);
        assert_eq!(field.label.as_deref(), Some("Given name"));
        assert_eq!(field.value.as_deref(), Some("Ada"));
    }

    #[test]
    fn disabling_a_focused_input_returns_accessibility_focus_to_the_window() {
        let (mut tree, input) = focused_input("Ada");
        tree.set_enabled(input, false).unwrap();

        assert_eq!(tree.focused(), None);
        assert_eq!(tree.accessibility().focus, tree.root());
        assert!(node(&tree, input).disabled);
    }

    #[test]
    fn a_disabled_input_rejects_assistive_edits() {
        let (mut tree, input) = focused_input("Ada");
        tree.set_enabled(input, false).unwrap();

        assert_eq!(
            tree.accessibility_action(input, AccessibilityAction::SetValue("Bea")),
            None
        );
        assert_eq!(node(&tree, input).value.as_deref(), Some("Ada"));
    }

    #[test]
    fn disabling_an_unfocused_control_keeps_focus_on_the_current_input() {
        let mut tree = control_tree();
        let button = append_control(&mut tree, Widget::button("Apply"));
        let input = append_control(&mut tree, Widget::input("Ada"));
        frame(&mut tree);
        tree.accessibility_action(input, AccessibilityAction::Focus);
        tree.set_enabled(button, false).unwrap();

        assert_eq!(tree.accessibility().focus, input);
        assert!(node(&tree, button).disabled);
    }

    #[test]
    fn an_assistive_press_leaves_keyboard_focus_on_the_input() {
        let mut tree = control_tree();
        let input = append_control(&mut tree, Widget::input("Ada"));
        let button = append_control(&mut tree, Widget::button("Apply"));
        frame(&mut tree);
        tree.accessibility_action(input, AccessibilityAction::Focus);

        assert_eq!(
            tree.accessibility_action(button, AccessibilityAction::Press),
            Some(WidgetAction::Activate(button))
        );
        assert_eq!(tree.accessibility().focus, input);
    }

    #[test]
    fn an_assistive_edit_filters_controls_and_unicode_line_separators() {
        let (mut tree, input) = focused_input("Ada");
        assert_eq!(
            tree.accessibility_action(
                input,
                AccessibilityAction::SetValue("A\r\nB\u{2028}C\u{2029}D\tE")
            ),
            Some(WidgetAction::Edit {
                node: input,
                value: "ABCDE".into(),
            })
        );
    }

    #[test]
    fn an_assistive_edit_proposal_leaves_the_value_untouched_until_commit() {
        let (mut tree, input) = focused_input("Ada");
        tree.accessibility_action(input, AccessibilityAction::SetValue("Bea"));
        assert_eq!(node(&tree, input).value.as_deref(), Some("Ada"));

        tree.set_input(input, "Bea").unwrap();
        assert_eq!(node(&tree, input).value.as_deref(), Some("Bea"));
    }

    #[test]
    fn committing_an_assistive_edit_moves_the_caret_to_the_end() {
        let (mut tree, input) = focused_input("Ada");
        tree.handle(WidgetEvent::Key(WidgetKey::Home));
        tree.accessibility_action(input, AccessibilityAction::SetValue("Zoë"));
        tree.set_input(input, "Zoë").unwrap();

        assert_eq!(
            tree.handle(WidgetEvent::Text("!")),
            Some(WidgetAction::Edit {
                node: input,
                value: "Zoë!".into(),
            })
        );
    }

    #[test]
    fn scrolling_hides_a_stale_accessibility_press_target() {
        let mut tree = WidgetTree::new(LayoutStyle {
            mode: LayoutMode::Scroll,
            height: Some(40.0),
            ..LayoutStyle::default()
        });
        let mut append = |label| {
            tree.append(
                tree.root(),
                LayoutStyle {
                    height: Some(40.0),
                    ..LayoutStyle::default()
                },
                Widget::button(label),
            )
            .unwrap()
        };
        let first = append("First");
        let second = append("Second");
        frame(&mut tree);
        tree.handle(WidgetEvent::Scroll {
            position: CONTROL_POINT,
            delta_y: 40.0,
        });
        frame(&mut tree);

        assert_eq!(tree.accessibility().nodes[0].children, [second]);
        assert_eq!(
            tree.accessibility_action(first, AccessibilityAction::Press),
            None
        );
        assert_eq!(
            tree.accessibility_action(second, AccessibilityAction::Press),
            Some(WidgetAction::Activate(second))
        );
    }
}
