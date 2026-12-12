use necrosis_diags::FileId;
use necrosis_infer::{infer, PulseDependency, PulseProjection};
use necrosis_react::{lower, RegionKind};
use necrosis_resolve::{query::Database, Module};

fn plans(source: &str) -> Vec<necrosis_react::SurfacePlan> {
    let mut db = Database::default();
    let file = FileId(0);
    db.set_source(file, source);
    let resolved = db.resolve(&[Module::new(file, ["app"])]);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    lower(&resolved, &typed).unwrap()
}

#[test]
fn batches_writes_and_propagates_through_derived_and_ambient() {
    let plans = plans(
        r#"
        surface Counter(count: pulse[int], other: pulse[int]) {
            derived doubled: int = count * 2;
            derived visible: bool = doubled > 1;
            ambient number: int = doubled {
                when visible {
                    Text("{doubled}")
                    Grid(columns: 1)
                }
                Grid(columns: ambient(number))
            }
            Text("{other}")
            Text("static")
        }
        "#,
    );
    let plan = &plans[0];
    let pulse = |index| PulseDependency {
        declaration: plan.parameters()[index],
        projections: Vec::new(),
    };
    let mut frame = plan.frame();
    frame.queue_pulse(&pulse(0));
    frame.queue_pulse(&pulse(0));
    let update = frame.flush();
    let kinds: Vec<_> = update.regions().map(|id| plan.regions()[id].kind).collect();
    assert_eq!(
        kinds,
        [
            RegionKind::Derived,
            RegionKind::Derived,
            RegionKind::Ambient,
            RegionKind::When,
            RegionKind::Element,
            RegionKind::Element,
        ]
    );
    assert!(update.needs_layout_and_paint());
    assert_eq!(frame.flush().regions().count(), 0);
    frame.queue_pulse(&pulse(1));
    assert_eq!(frame.flush().regions().collect::<Vec<_>>(), [7]);
}

#[test]
fn matches_literal_writes_against_runtime_indexes_and_slices() {
    let plans = plans(
        "surface GridView(cells: [pulse[int]; 3], index: int) {
             Grid(columns: cells[0])
             Grid(columns: cells[index])
             Grid(columns: cells[1..3][0])
         }",
    );
    let plan = &plans[0];
    let mut frame = plan.frame();
    frame.queue_pulse(&PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![PulseProjection::Index(2)],
    });
    assert_eq!(frame.flush().regions().collect::<Vec<_>>(), [1, 2]);
    frame.queue_pulse(&PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![PulseProjection::AnyIndex],
    });
    assert_eq!(frame.flush().regions().collect::<Vec<_>>(), [0, 1, 2]);
}

#[test]
fn inherited_ambient_and_unverified_calls_have_invalidation_inputs() {
    let plans = plans(
        r#"
        rite label() -> str { return "opaque"; }
        surface Root(count: pulse[int]) {
            ambient number: int = count { Child() }
        }
        surface Child {
            Grid(columns: ambient(number))
            Text(label())
            Text("static")
        }
        "#,
    );
    let root = &plans[0];
    let child = &plans[1];
    let mut parent_frame = root.frame();
    parent_frame.queue_pulse(&PulseDependency {
        declaration: root.parameters()[0],
        projections: Vec::new(),
    });
    let batch = parent_frame.flush();
    assert_eq!(batch.regions().collect::<Vec<_>>(), [0]);
    assert!(!batch.needs_layout_and_paint());
    let mut child_frame = child.frame();
    child_frame.queue_ambient(root.regions()[0].span);
    assert_eq!(child_frame.flush().regions().collect::<Vec<_>>(), [0, 1]);
}

fn verify_generated_invalidation(variant: usize, writes: usize) {
    use std::fmt::Write;

    // Track pulse membership independently as each expression is generated.
    // Seventy derived values and their Text readers exercise multiple mask words.
    let mut source =
        String::from("surface Generated(a: pulse[int], b: pulse[int], c: pulse[int]) {\n");
    let mut expected = Vec::new();
    for node in 0..70 {
        let input = (node + variant) % 3;
        let name = ["a", "b", "c"][input];
        let mut footprint = 1 << input;
        write!(source, "derived v{node}: int = {name}").unwrap();
        if node > 0 && (node + variant) % 4 != 0 {
            let first = (node * 7 + variant) % node;
            let second = (node * 3 + variant * 2 + 1) % node;
            write!(source, " + v{first} + v{second}").unwrap();
            footprint |= expected[first] | expected[second];
        }
        expected.push(footprint);
        source.push_str(";\n");
    }
    for node in 0..70 {
        writeln!(source, "Text(\"{{v{node}}}\")").unwrap();
    }
    source.push('}');
    let lowered = plans(&source);
    let plan = &lowered[0];
    let mut frame = plan.frame();
    for (index, &declaration) in plan.parameters().iter().enumerate() {
        if writes & (1 << index) != 0 {
            frame.queue_pulse(&PulseDependency {
                declaration,
                projections: vec![],
            });
        }
    }
    let wanted: Vec<_> = expected
        .iter()
        .cycle()
        .take(140)
        .enumerate()
        .filter_map(|(node, footprint)| (footprint & writes != 0).then_some(node))
        .collect();
    let update = frame.flush();
    assert_eq!(update.regions().collect::<Vec<_>>(), wanted);
    assert_eq!(update.needs_layout_and_paint(), !wanted.is_empty());
}

macro_rules! oracle_cases {
    ($($graph:ident => $variant:literal),+ $(,)?) => {
        $(
            mod $graph {
                macro_rules! check {
                    ($name:ident, $writes:literal) => {
                        #[test]
                        fn $name() {
                            super::verify_generated_invalidation($variant, $writes);
                        }
                    };
                }

                check!(no_writes, 0);
                check!(write_a, 1);
                check!(write_b, 2);
                check!(write_a_b, 3);
                check!(write_c, 4);
                check!(write_a_c, 5);
                check!(write_b_c, 6);
                check!(write_a_b_c, 7);
            }
        )+
    };
}

oracle_cases!(
    graph_00 => 0,
    graph_01 => 1,
    graph_02 => 2,
    graph_03 => 3,
    graph_04 => 4,
    graph_05 => 5,
    graph_06 => 6,
    graph_07 => 7,
    graph_08 => 8,
    graph_09 => 9,
    graph_10 => 10,
    graph_11 => 11,
);

#[test]
fn surface_instances_have_separate_pending_frames() {
    let lowered = plans("surface Screen(value: pulse[int]) { Text(\"{value}\") }");
    let plan = &lowered[0];
    let mut first = plan.frame();
    let mut second = plan.frame();
    first.queue_pulse(&PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![],
    });
    assert_eq!(second.flush().regions().count(), 0);
    assert_eq!(first.flush().regions().collect::<Vec<_>>(), [0]);
}

#[test]
fn handles_aliases_when_a_pulse_write_uses_the_original_binding() {
    let lowered = plans(
        "tissue Model { cells: [pulse[int]; 2], }
         surface View(model: Model) {
             vessel alias = model;
             derived copy: Model = model;
             derived local: int = alias.cells[0];
             derived computed: int = copy.cells[0];
             ambient theme: Model = model {
                 Grid(columns: ambient(theme).cells[0])
             }
             Grid(columns: local)
             Grid(columns: computed)
         }",
    );
    let plan = &lowered[0];
    let mut frame = plan.frame();
    frame.queue_pulse(&PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![
            PulseProjection::Field("cells".into()),
            PulseProjection::Index(0),
        ],
    });
    assert_eq!(frame.flush().regions().collect::<Vec<_>>(), [1, 2, 4, 5, 6],);
}

#[test]
fn immutable_surface_aliases_invalidate_only_the_pulse_they_read() {
    let lowered = plans(
        "tissue Model { cells: [pulse[int]; 2], }
         surface View(model: Model) {
             vessel alias = model;
             vessel copy = alias;
             derived value: int = copy.cells[0];
             Text(\"{value}\")
         }",
    );
    let plan = &lowered[0];
    let mut frame = plan.frame();
    let write = |index| PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![
            PulseProjection::Field("cells".into()),
            PulseProjection::Index(index),
        ],
    };
    frame.queue_pulse(&write(1));
    assert_eq!(frame.flush().regions().count(), 0);
    frame.queue_pulse(&write(0));
    assert_eq!(frame.flush().regions().collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn deferred_render_expressions_invalidate_conservatively() {
    let lowered = plans("surface View(value: pulse[int]) { Text(_) }");
    let plan = &lowered[0];
    assert!(plan.regions()[0].opaque);
    let mut frame = plan.frame();
    frame.queue_pulse(&PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![],
    });
    assert_eq!(frame.flush().regions().collect::<Vec<_>>(), [0]);
}

#[test]
fn routes_shared_pulses_to_bound_instances_and_rebinds_slots() {
    use necrosis_react::Runtime;

    let lowered = plans("surface Card(value: pulse[int]) { Text(\"{value}\") }");
    let plan = &lowered[0];
    let mut runtime = Runtime::default();
    let first = runtime.mount(plan, None).unwrap();
    let second = runtime.mount(plan, None).unwrap();
    let unrelated = runtime.mount(plan, None).unwrap();
    let shared = runtime.create_pulse();
    let other = runtime.create_pulse();
    let input = PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![],
    };
    runtime.bind_pulse(first, input.clone(), shared).unwrap();
    runtime.bind_pulse(second, input.clone(), shared).unwrap();
    runtime.bind_pulse(unrelated, input.clone(), other).unwrap();

    runtime.queue_pulse(shared).unwrap();
    runtime.queue_pulse(shared).unwrap();
    let update = runtime.flush();
    let dirty: Vec<_> = update
        .instances()
        .map(|(id, regions)| (id, regions.regions().collect::<Vec<_>>()))
        .collect();
    assert_eq!(dirty, [(first, vec![0]), (second, vec![0])]);
    assert!(update.needs_layout_and_paint());

    runtime.bind_pulse(second, input, other).unwrap();
    runtime.queue_pulse(shared).unwrap();
    assert_eq!(
        runtime
            .flush()
            .instances()
            .map(|(id, _)| id)
            .collect::<Vec<_>>(),
        [first]
    );
    runtime.unmount(first).unwrap();
    runtime.queue_pulse(shared).unwrap();
    assert_eq!(runtime.flush().instances().count(), 0);
}

#[test]
fn routes_inherited_ambient_changes_to_the_correct_subtree_in_one_flush() {
    use necrosis_react::Runtime;

    let lowered = plans(
        r"surface Parent(size: pulse[int]) {
               ambient columns: int = size { Child() }
           }
           surface Child {
               ambient nested: int = ambient(columns) { Leaf() }
           }
           surface Leaf { Grid(columns: ambient(nested)) }",
    );
    let [parent, child, leaf] = lowered.as_slice() else {
        panic!("three surfaces");
    };
    let mut runtime = Runtime::default();
    let root = runtime.mount(parent, None).unwrap();
    let middle = runtime.mount(child, Some(root)).unwrap();
    let end = runtime.mount(leaf, Some(middle)).unwrap();
    let second_root = runtime.mount(parent, None).unwrap();
    let other_child = runtime.mount(child, Some(second_root)).unwrap();

    runtime.bind_ambient(middle, root, 0).unwrap();
    runtime.bind_ambient(end, middle, 0).unwrap();
    runtime.bind_ambient(other_child, second_root, 0).unwrap();
    assert!(runtime.bind_ambient(other_child, root, 0).is_err());

    let pulse = runtime.create_pulse();
    runtime
        .bind_pulse(
            root,
            PulseDependency {
                declaration: parent.parameters()[0],
                projections: vec![],
            },
            pulse,
        )
        .unwrap();
    runtime.queue_pulse(pulse).unwrap();
    let update = runtime.flush();
    let dirty: Vec<_> = update
        .instances()
        .map(|(id, regions)| (id, regions.regions().collect::<Vec<_>>()))
        .collect();
    assert_eq!(dirty, [(root, vec![0]), (middle, vec![0]), (end, vec![0])]);
    assert!(update.needs_layout_and_paint());
    assert_eq!(runtime.flush().instances().count(), 0);

    runtime.unmount(root).unwrap();
    assert!(runtime.unmount(end).is_err());
    assert!(runtime.mount(leaf, Some(end)).is_err());
    runtime.queue_pulse(pulse).unwrap();
    assert_eq!(runtime.flush().instances().count(), 0);
}

#[test]
fn rebinding_one_slot_keeps_other_paths_to_the_same_cell_live() {
    use necrosis_react::{Runtime, RuntimeError};

    let lowered = plans(
        "surface GridView(cells: [pulse[int]; 2]) {
            Grid(columns: cells[0])
            Grid(columns: cells[1])
        }",
    );
    let plan = &lowered[0];
    let mut runtime = Runtime::default();
    let instance = runtime.mount(plan, None).unwrap();
    let shared = runtime.create_pulse();
    let replacement = runtime.create_pulse();
    let path = |projection| PulseDependency {
        declaration: plan.parameters()[0],
        projections: vec![projection],
    };
    assert_eq!(
        runtime.bind_pulse(instance, path(PulseProjection::AnyIndex), shared),
        Err(RuntimeError::NonConcretePath),
    );
    for index in 0..2 {
        runtime
            .bind_pulse(instance, path(PulseProjection::Index(index)), shared)
            .unwrap();
    }
    runtime
        .bind_pulse(instance, path(PulseProjection::Index(0)), replacement)
        .unwrap();
    runtime.queue_pulse(shared).unwrap();
    let batch = runtime.flush();
    assert_eq!(
        batch
            .instances()
            .next()
            .unwrap()
            .1
            .regions()
            .collect::<Vec<_>>(),
        [1]
    );

    runtime.release_pulse(shared).unwrap();
    assert_eq!(
        runtime.queue_pulse(shared),
        Err(RuntimeError::UnknownPulse(shared))
    );
    runtime.queue_pulse(replacement).unwrap();
    runtime.unmount(instance).unwrap();
    assert_eq!(runtime.flush().instances().count(), 0);
}

#[test]
fn child_mount_uses_the_provider_at_its_construction_site() {
    use necrosis_react::{Runtime, RuntimeError};

    let lowered = plans(
        "surface Root(outer: pulse[int], inner: pulse[int]) {
            ambient columns: int = outer {
                Branch()
                ambient columns: int = inner { Branch() }
            }
         }
         surface Branch { Leaf() }
         surface Leaf { Grid(columns: ambient(columns)) }",
    );
    let [root, branch, leaf] = lowered.as_slice() else {
        panic!("three surfaces");
    };
    let mut runtime = Runtime::default();
    let parent = runtime.mount(root, None).unwrap();
    assert_eq!(
        runtime.mount_child(leaf, parent, 1),
        Err(RuntimeError::InvalidConstructionSite)
    );
    let first = runtime.mount_child(branch, parent, 1).unwrap();
    let second = runtime.mount_child(branch, parent, 3).unwrap();
    let first_leaf = runtime.mount_child(leaf, first, 0).unwrap();
    let second_leaf = runtime.mount_child(leaf, second, 0).unwrap();
    for (param, expected_leaf) in [(0, first_leaf), (1, second_leaf)] {
        let pulse = runtime.create_pulse();
        runtime
            .bind_pulse(
                parent,
                PulseDependency {
                    declaration: root.parameters()[param],
                    projections: vec![],
                },
                pulse,
            )
            .unwrap();
        runtime.queue_pulse(pulse).unwrap();
        assert_eq!(
            runtime
                .flush()
                .instances()
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            [parent, expected_leaf]
        );
    }
}

#[test]
fn backend_applies_dirty_regions_before_one_layout_and_paint() {
    use necrosis_react::{FrameBackend, InstanceId, Runtime, Update};

    #[derive(Default)]
    struct Backend {
        updates: Vec<(InstanceId, Vec<usize>)>,
        passes: Vec<&'static str>,
    }

    impl FrameBackend for Backend {
        fn update(&mut self, instance: InstanceId, update: &Update) {
            assert!(self.passes.is_empty(), "update after layout began");
            self.updates.push((instance, update.regions().collect()));
        }

        fn layout(&mut self) {
            self.passes.push("layout");
        }

        fn paint(&mut self) {
            self.passes.push("paint");
        }
    }

    let lowered = plans(
        "surface Parent(size: pulse[int], unused: pulse[int]) {
            derived detached: int = unused * 2;
            ambient columns: int = size { Child() }
         }
         surface Child { Grid(columns: ambient(columns)) }",
    );
    let mut runtime = Runtime::default();
    let parent = runtime.mount(&lowered[0], None).unwrap();
    let child = runtime.mount_child(&lowered[1], parent, 2).unwrap();
    let mut backend = Backend::default();
    for index in [1, 0] {
        let pulse = runtime.create_pulse();
        runtime
            .bind_pulse(
                parent,
                PulseDependency {
                    declaration: lowered[0].parameters()[index],
                    projections: vec![],
                },
                pulse,
            )
            .unwrap();
        runtime.queue_pulse(pulse).unwrap();
        runtime.queue_pulse(pulse).unwrap();
        runtime.render_frame(&mut backend);
        if index == 1 {
            assert_eq!(backend.updates, [(parent, vec![0])]);
            assert!(backend.passes.is_empty());
            backend.updates.clear();
        }
    }
    assert_eq!(backend.updates, [(parent, vec![1]), (child, vec![0])]);
    assert_eq!(backend.passes, ["layout", "paint"]);
    runtime.render_frame(&mut backend);
    assert_eq!(backend.updates.len(), 2);
    assert_eq!(backend.passes.len(), 2);
}

#[test]
fn recursive_surface_reads_the_provider_from_its_parent_instance() {
    use necrosis_react::Runtime;

    let lowered = plans(
        "surface Root(size: pulse[int], other: pulse[int]) {
             ambient columns: int = 1 { Branch(size, other, true) }
         }
         surface Branch(size: pulse[int], other: pulse[int], show: bool) {
             Grid(columns: ambient(columns))
             when show {
                 ambient columns: int = size { Branch(other, other, false) }
             }
         }",
    );
    let mut runtime = Runtime::default();
    let root = runtime.mount(&lowered[0], None).unwrap();
    let parent = runtime.mount_child(&lowered[1], root, 1).unwrap();
    let child = runtime.mount_child(&lowered[1], parent, 3).unwrap();
    let pulse = runtime.create_pulse();
    runtime
        .bind_pulse(
            parent,
            PulseDependency {
                declaration: lowered[1].parameters()[0],
                projections: vec![],
            },
            pulse,
        )
        .unwrap();
    runtime.queue_pulse(pulse).unwrap();
    let batch = runtime.flush();
    let dirty: Vec<_> = batch
        .instances()
        .map(|(id, update)| (id, update.regions().collect::<Vec<_>>()))
        .collect();
    assert_eq!(dirty, [(parent, vec![2]), (child, vec![0])]);
}

#[test]
fn surface_plan_attaches_motion_operations_to_their_element() {
    use necrosis_react::MotionProperty;

    let plans = plans(
        "token motion.quick: duration = 180ms;
         surface Showcase(count: pulse[int]) {
             Column(motion_stagger: 45ms) {
                 motion_layout: token.motion.quick;
                 Text(\"Example\") {
                     motion_spring: 600ms;
                     motion_keyframes: 180ms;
                     motion_target: count > 0;
                     transition: token.motion.quick;
                 }
             }
         }",
    );
    let plan = &plans[0];
    let bindings: Vec<_> = plan
        .motion()
        .map(|binding| (binding.owner, binding.property))
        .collect();
    assert_eq!(
        bindings,
        [
            (Some(0), MotionProperty::Stagger),
            (Some(0), MotionProperty::Layout),
            (Some(2), MotionProperty::Spring),
            (Some(2), MotionProperty::Keyframes),
            (Some(2), MotionProperty::Target),
            (Some(2), MotionProperty::Transition),
        ]
    );
}

fn cached_plans(
    cache: &mut necrosis_react::PlanCache,
    edits: &[(FileId, &str)],
) -> Vec<std::sync::Arc<necrosis_react::SurfacePlan>> {
    let mut db = Database::default();
    let modules: Vec<_> = edits
        .iter()
        .map(|(id, source)| {
            db.set_source(*id, source);
            Module::new(*id, [format!("module{}", id.0)])
        })
        .collect();
    let resolved = db.resolve(&modules);
    let typed = infer(&resolved);
    assert!(typed.lesions.is_empty(), "{:?}", typed.lesions);
    cache.lower(&resolved, &typed).unwrap()
}

#[test]
fn edited_surface_keeps_unchanged_sibling_plan() {
    let mut cache = necrosis_react::PlanCache::default();
    let input = |label| {
        format!("surface Stable {{ Text(\"Keep\") }} surface Edited {{ Text(\"{label}\") }}")
    };
    let first = cached_plans(&mut cache, &[(FileId(0), &input("Before"))]);
    let second = cached_plans(&mut cache, &[(FileId(0), &input("After!"))]);
    assert!(std::sync::Arc::ptr_eq(&first[0], &second[0]));
    assert!(!std::sync::Arc::ptr_eq(&first[1], &second[1]));
}

#[test]
fn edit_in_another_tome_keeps_unaffected_surface_plan() {
    let mut cache = necrosis_react::PlanCache::default();
    let kept = "surface View { Text(\"Keep\") }";
    let first = cached_plans(
        &mut cache,
        &[(FileId(0), kept), (FileId(1), "surface Aside {}")],
    );
    let second = cached_plans(
        &mut cache,
        &[
            (FileId(0), kept),
            (FileId(1), "surface Aside { Text(\"Added\") }"),
        ],
    );
    assert!(std::sync::Arc::ptr_eq(&first[0], &second[0]));
    assert!(!std::sync::Arc::ptr_eq(&first[1], &second[1]));
}

#[test]
fn reused_constructor_plan_checks_child_declaration_span() {
    let mut cache = necrosis_react::PlanCache::default();
    let first = cached_plans(
        &mut cache,
        &[(FileId(0), "surface Root { Child() } surface Child {}")],
    );
    let second = cached_plans(
        &mut cache,
        &[(
            FileId(0),
            "surface Root { Child() } surface Child { Text(\"New\") }",
        )],
    );
    assert!(!std::sync::Arc::ptr_eq(&first[0], &second[0]));
    assert_eq!(
        second[0].regions()[0].child_surface,
        Some(second[1].declaration)
    );
}

#[test]
fn inherited_ambient_change_invalidates_unchanged_child_source() {
    let mut cache = necrosis_react::PlanCache::default();
    let reader = "surface Child { Grid(columns: ambient(number)) }";
    let first = cached_plans(
        &mut cache,
        &[(
            FileId(0),
            &format!("{reader} surface Root {{ ambient number: int = 1 {{ Child() }} }}"),
        )],
    );
    let second = cached_plans(
        &mut cache,
        &[(
            FileId(0),
            &format!(
                "{reader} surface Root {{ Text(\"Pad\") ambient number: int = 1 {{ Child() }} }}"
            ),
        )],
    );
    assert!(!std::sync::Arc::ptr_eq(&first[0], &second[0]));
    assert_ne!(
        first[0].regions()[0].ambient,
        second[0].regions()[0].ambient
    );
}

#[test]
fn removed_surface_is_evicted_from_the_plan_cache() {
    let mut cache = necrosis_react::PlanCache::default();
    let sources = "surface Keep {} surface Remove {}";
    let first = cached_plans(&mut cache, &[(FileId(0), sources)]);
    let kept = cached_plans(&mut cache, &[(FileId(0), "surface Keep {}")]);
    let restored = cached_plans(&mut cache, &[(FileId(0), sources)]);
    assert_eq!(kept.len(), 1);
    assert!(std::sync::Arc::ptr_eq(&first[0], &restored[0]));
    assert!(!std::sync::Arc::ptr_eq(&first[1], &restored[1]));
}

#[test]
fn runtime_keeps_dynamic_index_and_slice_routes() {
    let lowered = plans(
        "surface View(cells: [pulse[int]; 3], index: int) {
            Grid(columns: cells[0])
            Grid(columns: cells[index])
            Grid(columns: cells[1..3][0])
        }",
    );
    let plan = &lowered[0];
    let mut runtime = necrosis_react::Runtime::default();
    let instance = runtime.mount(plan, None).unwrap();
    let cell = runtime.create_pulse();
    runtime
        .bind_pulse(
            instance,
            PulseDependency {
                declaration: plan.parameters()[0],
                projections: vec![PulseProjection::Index(2)],
            },
            cell,
        )
        .unwrap();
    runtime.queue_pulse(cell).unwrap();
    assert_eq!(
        runtime
            .flush()
            .instances()
            .next()
            .unwrap()
            .1
            .regions()
            .collect::<Vec<_>>(),
        [1, 2]
    );
}

#[test]
fn opaque_regions_receive_writes_without_a_direct_route() {
    let lowered = plans("surface View() { Text(_) }");
    let mut runtime = necrosis_react::Runtime::default();
    let instance = runtime.mount(&lowered[0], None).unwrap();
    let cell = runtime.create_pulse();
    runtime.queue_pulse(cell).unwrap();
    let batch = runtime.flush();
    let (reader, update) = batch.instances().next().unwrap();
    assert_eq!(reader, instance);
    assert_eq!(update.regions().collect::<Vec<_>>(), [0]);
}

#[test]
fn indexed_paths_can_rebind_after_release_without_losing_queued_work() {
    let lowered = plans(
        r#"surface View(a: pulse[int], b: pulse[int]) {
            Text("{a}")
            Text("{b}")
        }"#,
    );
    let plan = &lowered[0];
    let mut runtime = necrosis_react::Runtime::default();
    let instance = runtime.mount(plan, None).unwrap();
    let shared = runtime.create_pulse();
    let replacement = runtime.create_pulse();
    let path = |index: usize| PulseDependency {
        declaration: plan.parameters()[index],
        projections: vec![],
    };
    runtime.bind_pulse(instance, path(0), shared).unwrap();
    runtime.bind_pulse(instance, path(1), shared).unwrap();
    runtime.bind_pulse(instance, path(1), shared).unwrap();

    runtime.queue_pulse(shared).unwrap();
    runtime.bind_pulse(instance, path(1), replacement).unwrap();
    runtime.release_pulse(shared).unwrap();
    let queued = runtime.flush();
    assert_eq!(
        queued
            .instances()
            .next()
            .unwrap()
            .1
            .regions()
            .collect::<Vec<_>>(),
        [0, 1]
    );

    let fresh = runtime.create_pulse();
    runtime.bind_pulse(instance, path(0), fresh).unwrap();
    runtime.queue_pulse(replacement).unwrap();
    let rebound = runtime.flush();
    assert_eq!(
        rebound
            .instances()
            .next()
            .unwrap()
            .1
            .regions()
            .collect::<Vec<_>>(),
        [1]
    );

    runtime.queue_pulse(fresh).unwrap();
    let restored = runtime.flush();
    assert_eq!(
        restored
            .instances()
            .next()
            .unwrap()
            .1
            .regions()
            .collect::<Vec<_>>(),
        [0]
    );
    runtime.unmount(instance).unwrap();
    runtime.queue_pulse(fresh).unwrap();
    runtime.queue_pulse(replacement).unwrap();
    assert_eq!(runtime.flush().instances().count(), 0);
}

mod routing_boundaries {
    use super::plans;
    use necrosis_infer::{PulseDependency, PulseProjection};
    use necrosis_react::{Runtime, RuntimeError, SurfacePlan};

    fn single_reader() -> Vec<SurfacePlan> {
        plans(r#"surface View(value: pulse[int]) { Text("{value}") }"#)
    }

    fn direct_path(plan: &SurfacePlan) -> PulseDependency {
        PulseDependency {
            declaration: plan.parameters()[0],
            projections: Vec::new(),
        }
    }

    macro_rules! nonconcrete_paths {
        ($($name:ident => $projection:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let lowered = single_reader();
                    let plan = &lowered[0];
                    let mut runtime = Runtime::default();
                    let instance = runtime.mount(plan, None).unwrap();
                    let pulse = runtime.create_pulse();
                    runtime.bind_pulse(instance, direct_path(plan), pulse).unwrap();
                    let mut invalid = direct_path(plan);
                    invalid.projections.push($projection);
                    assert_eq!(runtime.bind_pulse(instance, invalid, pulse), Err(RuntimeError::NonConcretePath));
                    runtime.queue_pulse(pulse).unwrap();
                    let pending = runtime.flush();
                    assert_eq!(pending.instances().next().unwrap().1.regions().collect::<Vec<_>>(), [0]);
                }
            )*
        };
    }

    nonconcrete_paths! {
        binding_rejects_a_negative_index => PulseProjection::Index(-1);
        binding_rejects_a_wildcard_index => PulseProjection::AnyIndex;
        binding_rejects_a_slice_projection => PulseProjection::Slice;
    }

    #[test]
    fn mounting_with_a_retired_parent_is_rejected() {
        let lowered = single_reader();
        let plan = &lowered[0];
        let mut runtime = Runtime::default();
        let parent = runtime.mount(plan, None).unwrap();
        runtime.unmount(parent).unwrap();
        assert_eq!(
            runtime.mount(plan, Some(parent)),
            Err(RuntimeError::UnknownInstance(parent))
        );
    }

    #[test]
    fn binding_to_a_retired_instance_leaves_the_pulse_unrouted() {
        let lowered = single_reader();
        let plan = &lowered[0];
        let mut runtime = Runtime::default();
        let instance = runtime.mount(plan, None).unwrap();
        let pulse = runtime.create_pulse();
        runtime.unmount(instance).unwrap();
        assert_eq!(
            runtime.bind_pulse(instance, direct_path(plan), pulse),
            Err(RuntimeError::UnknownInstance(instance))
        );
        runtime.queue_pulse(pulse).unwrap();
        assert_eq!(runtime.flush().instances().count(), 0);
    }

    #[test]
    fn a_retired_pulse_cannot_displace_a_live_route() {
        let lowered = single_reader();
        let plan = &lowered[0];
        let mut runtime = Runtime::default();
        let instance = runtime.mount(plan, None).unwrap();
        let retired = runtime.create_pulse();
        let live = runtime.create_pulse();
        runtime.release_pulse(retired).unwrap();
        runtime
            .bind_pulse(instance, direct_path(plan), live)
            .unwrap();
        assert_eq!(
            runtime.bind_pulse(instance, direct_path(plan), retired),
            Err(RuntimeError::UnknownPulse(retired))
        );
        runtime.queue_pulse(live).unwrap();
        assert!(runtime.flush().needs_layout_and_paint());
    }

    #[test]
    fn releasing_twice_cannot_retire_a_later_pulse() {
        let mut runtime = Runtime::default();
        let retired = runtime.create_pulse();
        runtime.release_pulse(retired).unwrap();
        let later = runtime.create_pulse();
        assert_eq!(
            runtime.release_pulse(retired),
            Err(RuntimeError::UnknownPulse(retired))
        );
        runtime.queue_pulse(later).unwrap();
    }

    #[test]
    fn unmounting_twice_cannot_remove_a_later_instance() {
        let lowered = single_reader();
        let plan = &lowered[0];
        let mut runtime = Runtime::default();
        let retired = runtime.mount(plan, None).unwrap();
        runtime.unmount(retired).unwrap();
        let later = runtime.mount(plan, None).unwrap();
        assert_eq!(
            runtime.unmount(retired),
            Err(RuntimeError::UnknownInstance(retired))
        );
        runtime.unmount(later).unwrap();
    }

    #[test]
    fn a_static_element_is_not_a_child_surface_construction_site() {
        let lowered =
            plans(r#"surface Parent { Text("leaf") Child() } surface Child { Text("child") }"#);
        let mut runtime = Runtime::default();
        let parent = runtime.mount(&lowered[0], None).unwrap();
        assert_eq!(
            runtime.mount_child(&lowered[1], parent, 0),
            Err(RuntimeError::InvalidConstructionSite)
        );
        runtime.mount_child(&lowered[1], parent, 1).unwrap();
    }

    fn ambient_reader() -> Vec<SurfacePlan> {
        plans(
            r#"
            surface Parent(value: pulse[int]) {
                ambient width: int = value { Child() }
                Text("leaf")
            }
            surface Child { Grid(columns: ambient(width)) }
        "#,
        )
    }

    #[test]
    fn ambient_binding_rejects_a_nonprovider_region() {
        let lowered = ambient_reader();
        let mut runtime = Runtime::default();
        let parent = runtime.mount(&lowered[0], None).unwrap();
        let child = runtime.mount_child(&lowered[1], parent, 1).unwrap();
        assert_eq!(
            runtime.bind_ambient(child, parent, 2),
            Err(RuntimeError::InvalidProvider)
        );
    }

    #[test]
    fn ambient_binding_rejects_an_out_of_bounds_region() {
        let lowered = ambient_reader();
        let mut runtime = Runtime::default();
        let parent = runtime.mount(&lowered[0], None).unwrap();
        let child = runtime.mount_child(&lowered[1], parent, 1).unwrap();
        assert_eq!(
            runtime.bind_ambient(child, parent, usize::MAX),
            Err(RuntimeError::InvalidProvider)
        );
    }

    #[test]
    fn ambient_provider_must_be_an_ancestor_even_at_the_same_source_site() {
        let lowered = ambient_reader();
        let mut runtime = Runtime::default();
        let parent = runtime.mount(&lowered[0], None).unwrap();
        let other = runtime.mount(&lowered[0], None).unwrap();
        let child = runtime.mount_child(&lowered[1], parent, 1).unwrap();
        assert_eq!(
            runtime.bind_ambient(child, other, 0),
            Err(RuntimeError::InvalidProvider)
        );
        runtime.bind_ambient(child, parent, 0).unwrap();
    }

    #[test]
    fn ambient_binding_rejects_a_retired_consumer() {
        let lowered = ambient_reader();
        let mut runtime = Runtime::default();
        let parent = runtime.mount(&lowered[0], None).unwrap();
        let child = runtime.mount_child(&lowered[1], parent, 1).unwrap();
        runtime.unmount(child).unwrap();
        assert_eq!(
            runtime.bind_ambient(child, parent, 0),
            Err(RuntimeError::UnknownInstance(child))
        );
    }
}
