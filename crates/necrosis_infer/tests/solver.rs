use necrosis_infer::{BindingMode, Solver, Ty, TypeError};

fn identity(param: Ty) -> Ty {
    Ty::Function(vec![param.clone()], Box::new(param))
}

#[test]
fn aliases_unify_through_nested_types() {
    let mut solver = Solver::default();
    let a = solver.fresh();
    let b = solver.fresh();
    solver.unify(&a, &b).unwrap();
    solver
        .unify(
            &Ty::Pulse(Box::new(a.clone())),
            &Ty::Pulse(Box::new(Ty::Int)),
        )
        .unwrap();
    assert_eq!(solver.normalize(&a), Ty::Int);
    assert_eq!(solver.normalize(&b), Ty::Int);
}

#[test]
fn rejects_recursive_types_through_aliases() {
    let mut solver = Solver::default();
    let a = solver.fresh();
    let b = solver.fresh();
    solver.unify(&a, &b).unwrap();
    assert!(matches!(
        solver.unify(&a, &Ty::Slice(Box::new(b))),
        Err(TypeError::Infinite { .. })
    ));
    solver.unify(&a, &Ty::Str).unwrap();
}

#[test]
fn failed_structural_constraints_roll_back_earlier_bindings() {
    let mut solver = Solver::default();
    let a = solver.fresh();
    let expected = Ty::Tuple(vec![a.clone(), Ty::Bool]);
    let found = Ty::Tuple(vec![Ty::Int, Ty::Str]);
    assert_eq!(
        solver.unify(&expected, &found),
        Err(TypeError::Mismatch {
            expected: Ty::Bool,
            found: Ty::Str
        })
    );
    assert_eq!(solver.normalize(&a), a);
    solver.unify(&a, &Ty::Float).unwrap();
}

#[test]
fn generalizes_only_eligible_variables_outside_the_environment() {
    let mut solver = Solver::default();
    let local = solver.fresh();
    let captured = solver.fresh();
    let ty = Ty::Function(vec![local], Box::new(captured.clone()));
    let scheme = solver.generalize(
        &ty,
        std::slice::from_ref(&captured),
        BindingMode::Generalizable,
    );
    let first = solver.instantiate(&scheme);
    let second = solver.instantiate(&scheme);
    solver
        .unify(&first, &Ty::Function(vec![Ty::Int], Box::new(Ty::Bool)))
        .unwrap();
    solver
        .unify(&second, &Ty::Function(vec![Ty::Str], Box::new(Ty::Bool)))
        .unwrap();
    assert_eq!(solver.normalize(&captured), Ty::Bool);
}

#[test]
fn restricted_bindings_reuse_one_type() {
    let mut solver = Solver::default();
    let param = solver.fresh();
    let scheme = solver.generalize(&identity(param), &[], BindingMode::Monomorphic);
    let first = solver.instantiate(&scheme);
    let second = solver.instantiate(&scheme);
    solver.unify(&first, &identity(Ty::Int)).unwrap();
    assert!(solver.unify(&second, &identity(Ty::Str)).is_err());
}

#[test]
fn one_instantiation_shares_all_occurrences_of_a_quantifier() {
    let mut solver = Solver::default();
    let param = solver.fresh();
    let scheme = solver.generalize(&identity(param), &[], BindingMode::Generalizable);
    let instance = solver.instantiate(&scheme);
    assert!(solver
        .unify(&instance, &Ty::Function(vec![Ty::Int], Box::new(Ty::Str)))
        .is_err());
}

#[test]
fn array_lengths_and_reference_mutability_are_part_of_the_type() {
    let mut solver = Solver::default();
    let element = solver.fresh();
    let array = Ty::Array(Box::new(element.clone()), 4);
    assert!(solver
        .unify(&array, &Ty::Array(Box::new(Ty::Int), 5))
        .is_err());
    assert_eq!(solver.normalize(&element), element);
    solver
        .unify(&array, &Ty::Array(Box::new(Ty::Int), 4))
        .unwrap();

    let shared = Ty::Ref {
        mutable: false,
        inner: Box::new(array.clone()),
    };
    let unique = Ty::Ref {
        mutable: true,
        inner: Box::new(array),
    };
    assert!(solver.unify(&shared, &unique).is_err());
}

#[test]
fn distinct_declared_types_do_not_unify_structurally() {
    use necrosis_resolve::SymbolId;

    let mut solver = Solver::default();
    let a = Ty::Named(SymbolId(0), vec![Ty::Int]);
    let b = Ty::Named(SymbolId(1), vec![Ty::Int]);
    assert!(solver.unify(&a, &b).is_err());

    let element = solver.fresh();
    solver
        .unify(&a, &Ty::Named(SymbolId(0), vec![element.clone()]))
        .unwrap();
    assert_eq!(solver.normalize(&element), Ty::Int);
}

#[test]
fn failed_constraints_restore_unions_as_well_as_bindings() {
    let mut solver = Solver::default();
    let a = solver.fresh();
    let b = solver.fresh();
    assert!(solver
        .unify(
            &Ty::Tuple(vec![a.clone(), Ty::Int]),
            &Ty::Tuple(vec![b.clone(), Ty::Bool]),
        )
        .is_err());
    solver.unify(&a, &Ty::Float).unwrap();
    solver.unify(&b, &Ty::Str).unwrap();
}
