use std::collections::{BTreeMap, VecDeque};

use necrosis_diags::{Lesion, Severity, Span};

use crate::lower::{Binding, BindingId, Event, EventKind, Graph};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Fact {
    uninitialized: bool,
    moved: Option<Span>,
}

impl Fact {
    fn merge(&mut self, other: Self) {
        self.uninitialized |= other.uninitialized;
        if let Some(other) = other.moved {
            self.record_move(other);
        }
    }

    fn record_move(&mut self, span: Span) {
        if self.moved.is_some_and(|first| first.start <= span.start) {
            return;
        }
        self.moved = Some(span);
    }
}

// Missing entries are initialized and available. Most blocks only carry
// a few outstanding moves or uninitialized vessels.
type State = BTreeMap<BindingId, BTreeMap<Vec<String>, Fact>>;

fn apply(state: &mut State, event: &Event) {
    match event.kind {
        EventKind::Uninitialized => {
            state.insert(
                event.binding,
                BTreeMap::from([(
                    Vec::new(),
                    Fact {
                        uninitialized: true,
                        moved: None,
                    },
                )]),
            );
        }
        EventKind::Write | EventKind::StoreBorrow(_) | EventKind::StoreAlias(_)
            if !event.fields.is_empty() =>
        {
            if let Some(facts) = state.get_mut(&event.binding) {
                facts.retain(|fields, _| !fields.starts_with(&event.fields));
                if facts.is_empty() {
                    state.remove(&event.binding);
                }
            }
        }
        EventKind::Write
        | EventKind::StoreBorrow(_)
        | EventKind::StoreAlias(_)
        | EventKind::ExtendAlias(_)
        | EventKind::EndScope => {
            state.remove(&event.binding);
        }
        EventKind::Move => state
            .entry(event.binding)
            .or_default()
            .entry(event.fields.clone())
            .or_default()
            .record_move(event.span),
        EventKind::Read
        | EventKind::DerefWrite
        | EventKind::MutBorrow
        | EventKind::ReserveBorrow
        | EventKind::ActivateBorrow(_)
        | EventKind::Escape
        | EventKind::EscapeBorrow { .. } => {}
    }
}

fn unavailable(state: &State, event: &Event, writing: bool) -> Fact {
    let mut result = Fact::default();
    if let Some(facts) = state.get(&event.binding) {
        for (fields, &fact) in facts {
            let ancestor = event.fields.starts_with(fields);
            let overlap = fields.starts_with(&event.fields) || ancestor;
            // A field write can replace moved descendants of that field,
            // but it needs storage that was initialized by its ancestors.
            if if writing {
                ancestor && fields.len() < event.fields.len()
            } else {
                overlap
            } {
                result.merge(fact);
            }
        }
    }
    result
}

pub(crate) fn analyze(graph: &Graph, lesions: &mut Vec<Lesion>) {
    let mut entries = vec![None; graph.blocks.len()];
    entries[0] = Some(State::new());
    let mut queue = VecDeque::from([0]);
    while let Some(block) = queue.pop_front() {
        let mut after = entries[block].as_ref().expect("reachable block").clone();
        for event in &graph.blocks[block].events {
            apply(&mut after, event);
        }
        for &successor in &graph.blocks[block].successors {
            if propagate(&mut entries[successor], &after) {
                queue.push_back(successor);
            }
        }
    }

    let mut used = vec![false; graph.bindings.len()];
    for (block, entry) in graph.blocks.iter().zip(entries) {
        let Some(mut facts) = entry else {
            continue;
        };
        for event in &block.events {
            if matches!(
                event.kind,
                EventKind::Read
                    | EventKind::Move
                    | EventKind::MutBorrow
                    | EventKind::DerefWrite
                    | EventKind::ReserveBorrow
                    | EventKind::ActivateBorrow(_)
            ) {
                used[event.binding] = true;
                let fact = unavailable(&facts, event, false);
                report_read(fact, &graph.bindings[event.binding], event.span, lesions);
            } else if !event.fields.is_empty()
                && matches!(
                    event.kind,
                    EventKind::Write | EventKind::StoreBorrow(_) | EventKind::StoreAlias(_)
                )
            {
                let fact = unavailable(&facts, event, true);
                report_read(fact, &graph.bindings[event.binding], event.span, lesions);
            }
            apply(&mut facts, event);
        }
    }

    for (binding, used) in graph.bindings.iter().zip(used) {
        if binding.report_unused && !used {
            let mut unused = lesion(
                "E303",
                binding.span,
                format!("vessel `{}` was never read", binding.name),
            );
            unused.prognosis = Some("prefix the name with `_` to acknowledge decay".into());
            lesions.push(unused);
        }
    }
}

fn propagate(entry: &mut Option<State>, input: &State) -> bool {
    let Some(existing) = entry else {
        *entry = Some(input.clone());
        return true;
    };
    let mut changed = false;
    for (&binding, projected) in input {
        let old = existing.entry(binding).or_default();
        for (fields, &new) in projected {
            let fact = old.entry(fields.clone()).or_default();
            let before = *fact;
            fact.merge(new);
            changed |= before != *fact;
        }
    }
    changed
}

fn report_read(fact: Fact, binding: &Binding, span: Span, lesions: &mut Vec<Lesion>) {
    if fact.uninitialized {
        let mut error = lesion(
            "E302",
            span,
            format!("vessel `{}` was uninitiated", binding.name),
        );
        error.reckoning.push(binding.span);
        lesions.push(error);
    } else if let Some(previous) = fact.moved {
        let mut error = lesion("E301", span, format!("vessel `{}` was moved", binding.name));
        if previous == span {
            error.cause = Some("a previous loop iteration may have moved this vessel".into());
        }
        error.reckoning.push(previous);
        lesions.push(error);
    }
}

fn lesion(code: &str, span: Span, message: String) -> Lesion {
    Lesion {
        severity: Severity::Error,
        code: code.into(),
        span,
        message,
        cause: None,
        reckoning: Vec::new(),
        prognosis: None,
    }
}
