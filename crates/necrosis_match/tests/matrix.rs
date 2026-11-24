use necrosis_match::{Constructor, Coverage, Pattern, Usefulness};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Boolean(bool),
    Pair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    Bool,
    Pair,
}

fn boolean(value: Option<bool>) -> Pattern<Tag, Ty> {
    value.map_or(Pattern::Wild(Ty::Bool), |value| {
        Pattern::Constructor(Tag::Boolean(value), Vec::new())
    })
}

fn pair(left: Option<bool>, right: Option<bool>) -> Pattern<Tag, Ty> {
    Pattern::Constructor(Tag::Pair, vec![boolean(left), boolean(right)])
}

fn domain(ty: Ty) -> Vec<Constructor<Tag, Ty>> {
    match ty {
        Ty::Bool => vec![
            (Tag::Boolean(false), Vec::new()),
            (Tag::Boolean(true), Vec::new()),
        ],
        Ty::Pair => vec![(Tag::Pair, vec![Ty::Bool, Ty::Bool])],
    }
}

fn matches(pattern: [Option<bool>; 2], value: [bool; 2]) -> bool {
    pattern
        .into_iter()
        .zip(value)
        .all(|(pattern, value)| pattern.is_none() || pattern == Some(value))
}

fn boolean_from(pattern: &Pattern<Tag, Ty>) -> bool {
    match pattern {
        Pattern::Constructor(Tag::Boolean(value), _) => *value,
        Pattern::Wild(_) => false,
        Pattern::Constructor(Tag::Pair, _) => panic!("expected a boolean"),
    }
}

#[test]
fn all_two_boolean_column_matrices_agree_with_explicit_values() {
    let values = [[false, false], [false, true], [true, false], [true, true]];
    let alternatives = [None, Some(false), Some(true)];
    let patterns: Vec<_> = alternatives
        .into_iter()
        .flat_map(|left| alternatives.into_iter().map(move |right| [left, right]))
        .collect();

    for matrix_bits in 0..(1 << patterns.len()) {
        let mut matrix = Coverage::new();
        let mut taken = [false; 4];
        for (index, [left, right]) in patterns.iter().copied().enumerate() {
            if matrix_bits & (1 << index) != 0 {
                matrix.add(pair(left, right));
                for (value, covered) in values.into_iter().zip(&mut taken) {
                    *covered |= matches([left, right], value);
                }
            }
        }
        for [left, right] in patterns.iter().copied() {
            let reachable = values
                .into_iter()
                .zip(taken)
                .any(|(value, covered)| !covered && matches([left, right], value));
            match matrix.test(
                Ty::Pair,
                pair(left, right),
                |ty| Some(domain(*ty)),
                |_, _| None,
            ) {
                Usefulness::Covered => assert!(!reachable, "matrix {matrix_bits:b}"),
                Usefulness::Uncovered(Pattern::Constructor(Tag::Pair, parts)) => {
                    assert!(reachable, "matrix {matrix_bits:b}");
                    let witness = [boolean_from(&parts[0]), boolean_from(&parts[1])];
                    assert!(matches([left, right], witness));
                    let slot = values.iter().position(|value| *value == witness).unwrap();
                    assert!(!taken[slot], "matrix {matrix_bits:b}, witness {witness:?}");
                }
                other => panic!("unexpected result {other:?} for matrix {matrix_bits:b}"),
            }
        }
    }
}
