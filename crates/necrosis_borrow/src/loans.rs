//! Liveness and provenance for named references.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use necrosis_diags::{Lesion, Severity, Span};

use crate::lower::{BindingId, Event, EventKind, Graph};

type Live = BTreeSet<BindingId>;
type Origins = BTreeMap<BindingId, BTreeSet<usize>>;

pub(crate) fn analyze(graph: &Graph, lesions: &mut Vec<Lesion>) {
    if graph.loans.is_empty() {
        for event in graph.blocks.iter().flat_map(|block| &block.events) {
            if matches!(event.kind, EventKind::EscapeBorrow) {
                report_escape(
                    graph,
                    event,
                    event.binding,
                    graph.bindings[event.binding].span,
                    lesions,
                );
            }
        }
        return;
    }

    let live_at_exit = solve_liveness(graph);
    let origins_at_entry = solve_origins(graph);

    for (index, entry) in origins_at_entry.into_iter().enumerate() {
        let Some(mut origins) = entry else {
            continue;
        };
        let block = &graph.blocks[index];
        let mut live = live_at_exit[index].clone();
        let live_at_event: Vec<_> = block
            .events
            .iter()
            .rev()
            .map(|event| {
                transfer_live(&mut live, event);
                live.clone()
            })
            .collect();
        for (event, live) in block.events.iter().zip(live_at_event.iter().rev()) {
            inspect(graph, event, live, &origins, lesions);
            transfer_origins(graph, &mut origins, event);
        }
    }
}

fn solve_liveness(graph: &Graph) -> Vec<Live> {
    let mut predecessors = vec![Vec::new(); graph.blocks.len()];
    for (index, block) in graph.blocks.iter().enumerate() {
        for &successor in &block.successors {
            predecessors[successor].push(index);
        }
    }
    let mut entries = vec![Live::new(); graph.blocks.len()];
    let mut exits = entries.clone();
    let mut queue: VecDeque<_> = (0..graph.blocks.len()).rev().collect();
    while let Some(index) = queue.pop_front() {
        let block = &graph.blocks[index];
        let exit: Live = block
            .successors
            .iter()
            .flat_map(|&next| entries[next].iter().copied())
            .collect();
        let mut entry = exit.clone();
        for event in block.events.iter().rev() {
            transfer_live(&mut entry, event);
        }
        exits[index] = exit;
        if entry != entries[index] {
            entries[index] = entry;
            queue.extend(predecessors[index].iter().copied());
        }
    }
    exits
}

fn transfer_live(live: &mut Live, event: &Event) {
    match event.kind {
        EventKind::Read
        | EventKind::Move
        | EventKind::MutBorrow
        | EventKind::DerefWrite
        | EventKind::Escape
        | EventKind::EscapeBorrow => {
            live.insert(event.binding);
        }
        EventKind::StoreAlias { source, .. } => {
            live.remove(&event.binding);
            live.insert(source);
        }
        EventKind::Write
        | EventKind::Uninitialized
        | EventKind::EndScope
        | EventKind::StoreBorrow(_) => {
            live.remove(&event.binding);
        }
    }
}

fn solve_origins(graph: &Graph) -> Vec<Option<Origins>> {
    let mut entries = vec![None; graph.blocks.len()];
    entries[0] = Some(Origins::new());
    let mut queue = VecDeque::from([0]);
    while let Some(index) = queue.pop_front() {
        let mut state = entries[index].as_ref().expect("reachable block").clone();
        let block = &graph.blocks[index];
        for event in &block.events {
            transfer_origins(graph, &mut state, event);
        }
        for &successor in &block.successors {
            if let Some(entry) = &mut entries[successor] {
                let mut changed = false;
                for (&holder, loans) in &state {
                    let before = entry.entry(holder).or_default();
                    let size = before.len();
                    before.extend(loans.iter().copied());
                    changed |= size != before.len();
                }
                if changed {
                    queue.push_back(successor);
                }
            } else {
                entries[successor] = Some(state.clone());
                queue.push_back(successor);
            }
        }
    }
    entries
}

fn transfer_origins(graph: &Graph, origins: &mut Origins, event: &Event) {
    match event.kind {
        EventKind::StoreBorrow(id) => {
            origins.insert(event.binding, BTreeSet::from([id]));
        }
        EventKind::StoreAlias { source, moved } => {
            let loans = if moved {
                origins.remove(&source)
            } else {
                origins.get(&source).cloned()
            };
            if let Some(loans) = loans {
                origins.insert(event.binding, loans);
            } else {
                origins.remove(&event.binding);
            }
        }
        EventKind::Write | EventKind::Uninitialized => {
            origins.remove(&event.binding);
        }
        EventKind::EndScope => {
            origins.remove(&event.binding);
            origins.retain(|_, loans| {
                loans.retain(|&loan| graph.loans[loan].lender != event.binding);
                !loans.is_empty()
            });
        }
        EventKind::Read
        | EventKind::Move
        | EventKind::MutBorrow
        | EventKind::DerefWrite
        | EventKind::Escape
        | EventKind::EscapeBorrow => {}
    }
}

fn inspect(
    graph: &Graph,
    event: &Event,
    live: &Live,
    origins: &Origins,
    lesions: &mut Vec<Lesion>,
) {
    match event.kind {
        EventKind::Escape => {
            if let Some(loans) = origins.get(&event.binding) {
                for &id in loans {
                    let loan = &graph.loans[id];
                    report_escape(graph, event, loan.lender, loan.origin, lesions);
                }
            }
        }
        EventKind::EscapeBorrow => {
            report_escape(
                graph,
                event,
                event.binding,
                graph.bindings[event.binding].span,
                lesions,
            );
        }
        EventKind::Read
        | EventKind::Write
        | EventKind::Move
        | EventKind::MutBorrow
        | EventKind::DerefWrite
        | EventKind::StoreBorrow(_)
        | EventKind::StoreAlias { .. }
        | EventKind::EndScope => {
            let loan = live
                .iter()
                .filter_map(|holder| origins.get(holder))
                .flatten()
                .map(|&id| &graph.loans[id])
                .find(|loan| {
                    loan.lender == event.binding
                        && (loan.fields.starts_with(&event.fields)
                            || event.fields.starts_with(&loan.fields))
                        && (loan.mutable || !matches!(event.kind, EventKind::Read))
                });
            if let Some(loan) = loan {
                if matches!(event.kind, EventKind::EndScope) {
                    report_escape(graph, event, loan.lender, loan.origin, lesions);
                } else {
                    let operation = match event.kind {
                        EventKind::Read => "read",
                        EventKind::Move => "move",
                        EventKind::MutBorrow => "mutably borrow",
                        _ => "write to",
                    };
                    let name = &graph.bindings[event.binding].name;
                    let (code, kind) = if loan.mutable {
                        ("E305", "mutably")
                    } else {
                        ("E304", "immutably")
                    };
                    lesions.push(lesion(
                        code,
                        event.span,
                        format!("cannot {operation} `{name}` while it is {kind} borrowed"),
                        loan.origin,
                    ));
                }
            }
        }
        EventKind::Uninitialized => {}
    }
}

fn report_escape(
    graph: &Graph,
    event: &Event,
    lender: BindingId,
    origin: Span,
    lesions: &mut Vec<Lesion>,
) {
    let name = &graph.bindings[lender].name;
    lesions.push(lesion(
        "E306",
        event.span,
        format!("borrow of `{name}` outlives its lender"),
        origin,
    ));
}

fn lesion(code: &str, span: Span, message: String, origin: Span) -> Lesion {
    Lesion {
        severity: Severity::Error,
        code: code.into(),
        span,
        message,
        cause: None,
        reckoning: vec![origin],
        prognosis: None,
    }
}
