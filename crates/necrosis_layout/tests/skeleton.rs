use necrosis_layout::{LayoutEngine, LayoutMode, LayoutStyle, LayoutTree, Point, Size};

#[test]
fn row_measures_children_in_parent_coordinates() {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Row,
        gap: 3.0,
        padding: 5.0,
        ..LayoutStyle::default()
    });
    let child = LayoutStyle {
        width: Some(10.0),
        height: Some(20.0),
        ..LayoutStyle::default()
    };
    tree.append(tree.root(), child).unwrap();
    let right = tree.append(tree.root(), child).unwrap();
    LayoutEngine::default()
        .layout(
            &mut tree,
            Size {
                width: 100.0,
                height: 60.0,
            },
            &[],
        )
        .unwrap();
    assert_eq!(
        tree.node(right).unwrap().layout().unwrap().bounds.origin,
        Point { x: 18.0, y: 5.0 }
    );
}

use std::num::NonZeroU32;

use necrosis_layout::{Align, Justify, LayoutError, NodeId, Rect, WidthRule};

fn size(width: f32, height: f32) -> Size {
    Size { width, height }
}

fn bounds(tree: &LayoutTree, id: NodeId) -> Rect {
    tree.node(id).unwrap().layout().unwrap().bounds
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        origin: Point { x, y },
        size: size(width, height),
    }
}

fn fixed(width: f32, height: f32) -> LayoutStyle {
    LayoutStyle {
        width: Some(width),
        height: Some(height),
        ..LayoutStyle::default()
    }
}

fn check_geometry(mode: LayoutMode, padding: f32) {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode,
        padding,
        gap: 4.0,
        ..LayoutStyle::default()
    });
    let root = tree.root();
    let first = tree.append(root, fixed(20.0, 16.0)).unwrap();
    let second = tree.append(root, fixed(24.0, 16.0)).unwrap();
    let viewport = size(100.0 + 2.0 * padding, 60.0 + 2.0 * padding);
    LayoutEngine::default()
        .layout(&mut tree, viewport, &[])
        .unwrap();
    let (x, y) = match mode {
        LayoutMode::Row => (24.0, 0.0),
        LayoutMode::Column | LayoutMode::Scroll => (0.0, 20.0),
        LayoutMode::Overlay => (0.0, 0.0),
        LayoutMode::Grid { .. } => (52.0, 0.0),
        _ => unreachable!(),
    };
    assert_eq!(
        bounds(&tree, root),
        rect(0.0, 0.0, viewport.width, viewport.height)
    );
    assert_eq!(bounds(&tree, first), rect(padding, padding, 20.0, 16.0));
    assert_eq!(
        bounds(&tree, second),
        rect(padding + x, padding + y, 24.0, 16.0)
    );
}

fn row(padding: f32) {
    check_geometry(LayoutMode::Row, padding);
}
fn column(padding: f32) {
    check_geometry(LayoutMode::Column, padding);
}
fn scroll(padding: f32) {
    check_geometry(LayoutMode::Scroll, padding);
}
fn overlay(padding: f32) {
    check_geometry(LayoutMode::Overlay, padding);
}
fn grid(padding: f32) {
    check_geometry(
        LayoutMode::Grid {
            columns: NonZeroU32::new(2),
            rows: NonZeroU32::new(1),
        },
        padding,
    );
}

fn spacer(extra: f32) {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Row,
        ..LayoutStyle::default()
    });
    let root = tree.root();
    tree.append(root, fixed(20.0, 10.0)).unwrap();
    let middle = tree
        .append(
            root,
            LayoutStyle {
                mode: LayoutMode::Spacer,
                ..LayoutStyle::default()
            },
        )
        .unwrap();
    let end = tree.append(root, fixed(20.0, 10.0)).unwrap();
    LayoutEngine::default()
        .layout(&mut tree, size(40.0 + extra, 20.0), &[])
        .unwrap();
    assert_eq!(bounds(&tree, middle), rect(20.0, 0.0, extra, 20.0));
    assert_eq!(bounds(&tree, end), rect(20.0 + extra, 0.0, 20.0, 10.0));
}

fn align(extra: f32) {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Row,
        align: Align::Center,
        justify: Justify::End,
        ..LayoutStyle::default()
    });
    let child = tree.append(tree.root(), fixed(15.0, 10.0)).unwrap();
    LayoutEngine::default()
        .layout(&mut tree, size(15.0 + extra, 10.0 + extra), &[])
        .unwrap();
    assert_eq!(bounds(&tree, child), rect(extra, extra / 2.0, 15.0, 10.0));
}

fn scroll_extent(extra: f32) {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Scroll,
        ..LayoutStyle::default()
    });
    tree.append(tree.root(), fixed(15.0, 20.0 + extra)).unwrap();
    LayoutEngine::default()
        .layout(&mut tree, size(20.0, 20.0), &[])
        .unwrap();
    assert_eq!(
        tree.node(tree.root())
            .unwrap()
            .layout()
            .unwrap()
            .content_size,
        size(15.0, 20.0 + extra)
    );
}

macro_rules! goldens {
    ($($name:ident),+ $(,)?) => {
        $(
            mod $name {
                macro_rules! case {
                    ($case:ident, $spacing:literal) => {
                        #[test]
                        fn $case() {
                            super::$name($spacing);
                        }
                    };
                }
                case!(zero, 0.0);
                case!(one, 1.0);
                case!(fractional, 2.5);
                case!(medium, 8.0);
                case!(wide, 48.0);
            }
        )+
    };
}

goldens!(
    row,
    column,
    grid,
    overlay,
    scroll,
    spacer,
    align,
    scroll_extent
);

#[test]
fn breakpoint_uses_parent_content_width_and_reverts_after_resize() {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        padding: 8.0,
        ..LayoutStyle::default()
    });
    let child = tree.append(tree.root(), fixed(12.0, 8.0)).unwrap();
    let rules = [WidthRule {
        node: child,
        min_width: Some(64.0),
        max_width: Some(100.0),
        style: fixed(24.0, 8.0),
    }];
    let mut engine = LayoutEngine::default();
    for (viewport, expected) in [
        (79.0, 12.0),
        (80.0, 24.0),
        (115.0, 24.0),
        (116.0, 12.0),
        (65.0, 12.0),
    ] {
        engine
            .layout(&mut tree, size(viewport, 50.0), &rules)
            .unwrap();
        assert_eq!(bounds(&tree, child), rect(8.0, 8.0, expected, 8.0));
    }
}

#[test]
fn changing_one_leaf_preserves_other_intrinsic_cache_entries() {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        align: Align::Start,
        ..LayoutStyle::default()
    });
    let a = tree.append(tree.root(), LayoutStyle::default()).unwrap();
    let b = tree.append(tree.root(), LayoutStyle::default()).unwrap();
    tree.set_intrinsic_size(a, size(10.0, 15.0)).unwrap();
    tree.set_intrinsic_size(b, size(10.0, 15.0)).unwrap();
    let mut engine = LayoutEngine::default();
    let viewport = size(80.0, 60.0);
    let initial = engine.layout(&mut tree, viewport, &[]).unwrap();
    assert_eq!(
        engine
            .layout(&mut tree, viewport, &[])
            .unwrap()
            .measured_leaves,
        0
    );
    tree.set_intrinsic_size(a, size(10.0, 20.0)).unwrap();
    let edited = engine.layout(&mut tree, viewport, &[]).unwrap();
    assert!(edited.measured_leaves > 0 && edited.measured_leaves < initial.measured_leaves);
    assert_eq!(bounds(&tree, b), rect(0.0, 20.0, 10.0, 15.0));
}

#[test]
fn invalid_layout_preserves_committed_measurements() {
    let mut tree = LayoutTree::new(LayoutStyle::default());
    let mut engine = LayoutEngine::default();
    engine.layout(&mut tree, size(80.0, 60.0), &[]).unwrap();
    assert_eq!(
        engine
            .layout(&mut tree, size(f32::NAN, 60.0), &[])
            .unwrap_err(),
        LayoutError::InvalidInput
    );
    assert_eq!(bounds(&tree, tree.root()), rect(0.0, 0.0, 80.0, 60.0));
}

#[test]
fn cyclic_parent_width_rule_leaves_previous_layout_intact() {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        align: Align::Start,
        ..LayoutStyle::default()
    });
    let parent = tree
        .append(
            tree.root(),
            LayoutStyle {
                mode: LayoutMode::Column,
                align: Align::Start,
                ..LayoutStyle::default()
            },
        )
        .unwrap();
    let child = tree.append(parent, fixed(120.0, 10.0)).unwrap();
    let mut engine = LayoutEngine::default();
    let viewport = size(200.0, 60.0);
    engine.layout(&mut tree, viewport, &[]).unwrap();
    let old = bounds(&tree, child);
    let rules = [WidthRule {
        node: child,
        min_width: Some(80.0),
        max_width: None,
        style: fixed(20.0, 10.0),
    }];
    assert_eq!(
        engine.layout(&mut tree, viewport, &rules).unwrap_err(),
        LayoutError::UnstableBreakpoints,
    );
    assert_eq!(bounds(&tree, child), old);
    engine.layout(&mut tree, viewport, &[]).unwrap();
    assert_eq!(bounds(&tree, child), old);
}

fn check_retained_subtree_visibility(mode: LayoutMode) {
    let container = LayoutStyle {
        mode,
        gap: 5.0,
        padding: 3.0,
        ..LayoutStyle::default()
    };
    let mut tree = LayoutTree::new(container);
    let root = tree.root();
    let branch = tree
        .append(
            root,
            LayoutStyle {
                mode: LayoutMode::Column,
                ..fixed(48.0, 52.0)
            },
        )
        .unwrap();
    let leaf = tree.append(branch, fixed(20.0, 16.0)).unwrap();
    let sibling = tree.append(root, fixed(24.0, 44.0)).unwrap();
    let viewport = size(96.0, 66.0);
    let mut engine = LayoutEngine::default();
    engine.layout(&mut tree, viewport, &[]).unwrap();
    let shown = [branch, leaf, sibling].map(|node| bounds(&tree, node));

    let mut without_branch = LayoutTree::new(container);
    let expected = without_branch
        .append(without_branch.root(), fixed(24.0, 44.0))
        .unwrap();
    LayoutEngine::default()
        .layout(&mut without_branch, viewport, &[])
        .unwrap();

    tree.set_hidden(branch, true);
    engine.layout(&mut tree, viewport, &[]).unwrap();
    assert_eq!(bounds(&tree, branch), rect(0.0, 0.0, 0.0, 0.0));
    assert_eq!(bounds(&tree, leaf), rect(0.0, 0.0, 0.0, 0.0));
    assert_eq!(bounds(&tree, sibling), bounds(&without_branch, expected));
    assert_eq!(
        tree.node(root).unwrap().layout(),
        without_branch.node(without_branch.root()).unwrap().layout()
    );
    assert_eq!(tree.node(branch).unwrap().children(), &[leaf]);
    assert_eq!(tree.node(leaf).unwrap().parent(), Some(branch));

    tree.set_hidden(branch, false);
    engine.layout(&mut tree, viewport, &[]).unwrap();
    assert_eq!(
        [branch, leaf, sibling].map(|node| bounds(&tree, node)),
        shown
    );
    assert_eq!(
        engine
            .layout(&mut tree, viewport, &[])
            .unwrap()
            .measured_leaves,
        0
    );
}

macro_rules! visibility_cases {
    ($($name:ident => $mode:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                check_retained_subtree_visibility($mode);
            }
        )+
    };
}

visibility_cases!(
    hidden_subtree_does_not_occupy_row_space => LayoutMode::Row,
    hidden_subtree_does_not_occupy_column_space => LayoutMode::Column,
    hidden_subtree_does_not_occupy_grid_cell => LayoutMode::Grid { columns: NonZeroU32::new(2), rows: None },
    hidden_subtree_does_not_affect_overlay_extent => LayoutMode::Overlay,
    hidden_subtree_does_not_affect_scroll_extent => LayoutMode::Scroll,
);

fn check_row_distribution(justify: Justify, first_x: f32, second_x: f32) {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Row,
        justify,
        ..LayoutStyle::default()
    });
    let first = tree.append(tree.root(), fixed(20.0, 10.0)).unwrap();
    let second = tree.append(tree.root(), fixed(20.0, 10.0)).unwrap();
    LayoutEngine::default()
        .layout(&mut tree, size(100.0, 25.0), &[])
        .unwrap();
    assert_eq!(bounds(&tree, first), rect(first_x, 0.0, 20.0, 10.0));
    assert_eq!(bounds(&tree, second), rect(second_x, 0.0, 20.0, 10.0));
}

macro_rules! row_distribution {
    ($($name:ident: $justify:ident => $first:literal, $second:literal;)*) => {
        $(
            #[test]
            fn $name() {
                check_row_distribution(Justify::$justify, $first, $second);
            }
        )*
    };
}

row_distribution! {
    row_justify_start_keeps_free_space_after_items: Start => 0.0, 20.0;
    row_justify_end_keeps_free_space_before_items: End => 60.0, 80.0;
    row_justify_center_splits_free_space_at_edges: Center => 30.0, 50.0;
    row_space_between_keeps_edges_flush: SpaceBetween => 0.0, 80.0;
    row_space_around_halves_the_gap_at_outer_edges: SpaceAround => 15.0, 65.0;
    row_space_evenly_matches_outer_and_inner_gaps: SpaceEvenly => 20.0, 60.0;
}

fn check_row_cross_axis(align: Align, y: f32, height: f32) {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Row,
        align,
        ..LayoutStyle::default()
    });
    let child = tree
        .append(
            tree.root(),
            LayoutStyle {
                width: Some(20.0),
                ..LayoutStyle::default()
            },
        )
        .unwrap();
    tree.set_intrinsic_size(child, size(20.0, 20.0)).unwrap();
    LayoutEngine::default()
        .layout(&mut tree, size(100.0, 50.0), &[])
        .unwrap();
    assert_eq!(bounds(&tree, child), rect(0.0, y, 20.0, height));
}

macro_rules! row_cross_axis {
    ($($name:ident: $align:ident => $y:literal, $height:literal;)*) => {
        $(
            #[test]
            fn $name() {
                check_row_cross_axis(Align::$align, $y, $height);
            }
        )*
    };
}

row_cross_axis! {
    row_align_start_preserves_intrinsic_height_at_top: Start => 0.0, 20.0;
    row_align_end_preserves_intrinsic_height_at_bottom: End => 30.0, 20.0;
    row_align_center_centers_intrinsic_height: Center => 15.0, 20.0;
    row_align_stretch_fills_an_auto_cross_dimension: Stretch => 0.0, 50.0;
}

fn rejects_child_style(style: LayoutStyle) {
    let mut tree = LayoutTree::new(LayoutStyle::default());
    let child = tree.append(tree.root(), fixed(20.0, 20.0)).unwrap();
    let mut engine = LayoutEngine::default();
    let viewport = size(80.0, 60.0);
    engine.layout(&mut tree, viewport, &[]).unwrap();
    let previous = bounds(&tree, child);
    *tree.style_mut(child).unwrap() = style;
    assert_eq!(
        engine.layout(&mut tree, viewport, &[]).unwrap_err(),
        LayoutError::InvalidInput
    );
    assert_eq!(bounds(&tree, child), previous);
}

macro_rules! rejects_child_styles {
    ($($name:ident => $field:ident: $value:expr;)*) => {
        $(
            #[test]
            fn $name() {
                rejects_child_style(LayoutStyle { $field: $value, ..LayoutStyle::default() });
            }
        )*
    };
}

rejects_child_styles! {
    rejects_negative_explicit_width => width: Some(-1.0);
    rejects_infinite_explicit_height => height: Some(f32::INFINITY);
    rejects_nan_padding => padding: f32::NAN;
    rejects_negative_gap => gap: -0.25;
    rejects_grid_columns_above_the_track_limit => mode: LayoutMode::Grid {
        columns: NonZeroU32::new(4097), rows: None,
    };
}

#[test]
fn rejects_negative_intrinsic_height() {
    let mut tree = LayoutTree::new(LayoutStyle::default());
    let leaf = tree.append(tree.root(), LayoutStyle::default()).unwrap();
    tree.set_intrinsic_size(leaf, size(12.0, -1.0)).unwrap();
    assert_eq!(
        LayoutEngine::default()
            .layout(&mut tree, size(80.0, 60.0), &[])
            .unwrap_err(),
        LayoutError::InvalidInput,
    );
    assert!(tree.node(leaf).unwrap().layout().is_none());
}

#[test]
fn rejects_nonfinite_minimum_content_width() {
    let mut tree = LayoutTree::new(LayoutStyle::default());
    let leaf = tree.append(tree.root(), LayoutStyle::default()).unwrap();
    tree.set_intrinsic_min_width(leaf, Some(f32::INFINITY))
        .unwrap();
    assert_eq!(
        LayoutEngine::default()
            .layout(&mut tree, size(80.0, 60.0), &[])
            .unwrap_err(),
        LayoutError::InvalidInput,
    );
}

#[test]
fn rejects_a_rule_with_equal_minimum_and_exclusive_maximum() {
    let mut tree = LayoutTree::new(LayoutStyle::default());
    let rule = WidthRule {
        node: tree.root(),
        min_width: Some(40.0),
        max_width: Some(40.0),
        style: fixed(12.0, 8.0),
    };
    assert_eq!(
        LayoutEngine::default()
            .layout(&mut tree, size(80.0, 60.0), &[rule])
            .unwrap_err(),
        LayoutError::InvalidInput,
    );
}

#[test]
fn overlapping_breakpoints_use_the_last_match_and_fall_back_on_resize() {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Column,
        ..LayoutStyle::default()
    });
    let child = tree.append(tree.root(), fixed(12.0, 8.0)).unwrap();
    let rules = [
        WidthRule {
            node: child,
            min_width: Some(40.0),
            max_width: None,
            style: fixed(24.0, 8.0),
        },
        WidthRule {
            node: child,
            min_width: Some(60.0),
            max_width: None,
            style: fixed(36.0, 8.0),
        },
    ];
    let mut engine = LayoutEngine::default();
    for (width, expected) in [(64.0, 36.0), (50.0, 24.0), (35.0, 12.0)] {
        engine.layout(&mut tree, size(width, 60.0), &rules).unwrap();
        assert_eq!(bounds(&tree, child), rect(0.0, 0.0, expected, 8.0));
    }
}

#[test]
fn appending_a_sibling_updates_the_retained_solver_in_document_order() {
    let mut tree = LayoutTree::new(LayoutStyle {
        mode: LayoutMode::Row,
        gap: 6.0,
        ..LayoutStyle::default()
    });
    let first = tree.append(tree.root(), fixed(20.0, 8.0)).unwrap();
    let mut engine = LayoutEngine::default();
    let viewport = size(80.0, 40.0);
    engine.layout(&mut tree, viewport, &[]).unwrap();
    let second = tree.append(tree.root(), fixed(24.0, 10.0)).unwrap();
    engine.layout(&mut tree, viewport, &[]).unwrap();
    assert_eq!(bounds(&tree, first), rect(0.0, 0.0, 20.0, 8.0));
    assert_eq!(bounds(&tree, second), rect(26.0, 0.0, 24.0, 10.0));
    assert_eq!(tree.node(tree.root()).unwrap().children(), &[first, second]);
}
