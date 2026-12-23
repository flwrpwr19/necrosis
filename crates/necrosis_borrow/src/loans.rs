//! Liveness and provenance for named references.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use necrosis_diags::{Lesion, Severity, Span};

use crate::lower::{Alias, BindingId, Event, EventKind, Graph, Loan};

type Live = BTreeSet<(BindingId, Vec<String>)>;
type ProjectedOrigins = BTreeMap<Vec<String>, BTreeSet<Origin>>;
type Origins = BTreeMap<BindingId, ProjectedOrigins>;

fn overlaps(left: &[String], right: &[String]) -> bool {
    left.starts_with(right) || right.starts_with(left)
}

fn origins_at<'a>(
    origins: &'a Origins,
    binding: BindingId,
    fields: &'a [String],
) -> impl Iterator<Item = Origin> + 'a {
    origins
        .get(&binding)
        .into_iter()
        .flatten()
        .filter(move |(path, _)| overlaps(path, fields))
        .flat_map(|(_, origins)| origins.iter().copied())
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Parameter(BindingId),
    Loan(usize),
}

pub(crate) fn analyze(graph: &Graph, lesions: &mut Vec<Lesion>) {
    if graph.loans.is_empty()
        && !graph
            .blocks
            .iter()
            .flat_map(|block| &block.events)
            .any(|event| {
                matches!(
                    event.kind,
                    EventKind::Escape | EventKind::EscapeBorrow { .. }
                )
            })
    {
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
            .flat_map(|&next| entries[next].iter().cloned())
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
    let remove = |live: &mut Live| {
        live.retain(|(binding, fields)| {
            *binding != event.binding || !fields.starts_with(&event.fields)
        });
    };
    match event.kind {
        EventKind::Read
        | EventKind::Move
        | EventKind::MutBorrow
        | EventKind::ReserveBorrow
        | EventKind::ActivateBorrow(_)
        | EventKind::DerefWrite
        | EventKind::Escape
        | EventKind::EscapeBorrow { .. } => {
            live.insert((event.binding, event.fields.clone()));
        }
        EventKind::StoreAlias(ref alias) => {
            remove(live);
            live.insert((alias.source, alias.fields.clone()));
        }
        EventKind::ExtendAlias(ref alias) => {
            live.insert((alias.source, alias.fields.clone()));
        }
        EventKind::Write
        | EventKind::Uninitialized
        | EventKind::EndScope
        | EventKind::StoreBorrow(_) => {
            remove(live);
        }
    }
}

fn solve_origins(graph: &Graph) -> Vec<Option<Origins>> {
    let mut entries: Vec<Option<Origins>> = vec![None; graph.blocks.len()];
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
                for (&holder, fields) in &state {
                    let prior = entry.entry(holder).or_default();
                    for (path, loans) in fields {
                        let before = prior.entry(path.clone()).or_default();
                        let size = before.len();
                        before.extend(loans.iter().copied());
                        changed |= size != before.len();
                    }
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

fn clear_origins(origins: &mut Origins, binding: BindingId, fields: &[String]) {
    if let Some(paths) = origins.get_mut(&binding) {
        paths.retain(|path, _| !path.starts_with(fields));
        if paths.is_empty() {
            origins.remove(&binding);
        }
    }
}

fn alias_origins(origins: &mut Origins, event: &Event, alias: &Alias) {
    let mut copied = ProjectedOrigins::new();
    if let Some(paths) = origins.get(&alias.source) {
        for (path, loans) in paths {
            if !overlaps(path, &alias.fields) {
                continue;
            }
            let mut target = event.fields.clone();
            if !alias.flatten {
                // An opaque ancestor can contribute to any descendant.
                target.extend(
                    path.strip_prefix(alias.fields.as_slice())
                        .unwrap_or(&[])
                        .iter()
                        .cloned(),
                );
            }
            copied.entry(target).or_default().extend(loans);
        }
    }
    if alias.moved {
        clear_origins(origins, alias.source, &alias.fields);
    }
    if matches!(event.kind, EventKind::StoreAlias(_)) {
        clear_origins(origins, event.binding, &event.fields);
    }
    if !copied.is_empty() {
        let dest = origins.entry(event.binding).or_default();
        for (path, loans) in copied {
            dest.entry(path).or_default().extend(loans);
        }
    }
}

fn transfer_origins(graph: &Graph, origins: &mut Origins, event: &Event) {
    match event.kind {
        EventKind::StoreBorrow(id) => {
            clear_origins(origins, event.binding, &event.fields);
            origins
                .entry(event.binding)
                .or_default()
                .insert(event.fields.clone(), BTreeSet::from([Origin::Loan(id)]));
        }
        EventKind::StoreAlias(ref alias) | EventKind::ExtendAlias(ref alias) => {
            alias_origins(origins, event, alias);
        }
        EventKind::Write
            if event.binding < graph.parameter_count
                && event.span == graph.bindings[event.binding].span
                && graph.bindings[event.binding].holds_loan =>
        {
            origins.insert(
                event.binding,
                BTreeMap::from([(
                    Vec::new(),
                    BTreeSet::from([Origin::Parameter(event.binding)]),
                )]),
            );
        }
        EventKind::Write | EventKind::Uninitialized => {
            clear_origins(origins, event.binding, &event.fields);
        }
        EventKind::EndScope => {
            origins.remove(&event.binding);
            origins.retain(|_, fields| {
                fields.retain(|_, loans| {
                    loans.retain(|loan| match *loan {
                        Origin::Loan(id) => graph.loans[id].lender != event.binding,
                        Origin::Parameter(_) => true,
                    });
                    !loans.is_empty()
                });
                !fields.is_empty()
            });
        }
        EventKind::Read
        | EventKind::Move
        | EventKind::MutBorrow
        | EventKind::ReserveBorrow
        | EventKind::ActivateBorrow(_)
        | EventKind::DerefWrite
        | EventKind::Escape
        | EventKind::EscapeBorrow { .. } => {}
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
        EventKind::Escape | EventKind::EscapeBorrow { indirect: true } => {
            inspect_escape(graph, event, origins, lesions);
        }
        EventKind::EscapeBorrow { indirect: false } => {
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
        | EventKind::ReserveBorrow
        | EventKind::ActivateBorrow(_)
        | EventKind::DerefWrite
        | EventKind::StoreBorrow(_)
        | EventKind::StoreAlias(_)
        | EventKind::ExtendAlias(_)
        | EventKind::EndScope => {
            let loan = active_loans(graph, live, origins)
                .into_iter()
                .filter(|&id| {
                    !matches!(event.kind,
                    EventKind::ActivateBorrow(own) if id == own)
                })
                .map(|id| &graph.loans[id])
                .find(|loan| {
                    loan.lender == event.binding
                        && overlaps(&loan.fields, &event.fields)
                        && (loan.mutable
                            || !matches!(event.kind, EventKind::Read | EventKind::ReserveBorrow))
                });
            if let Some(loan) = loan {
                if matches!(event.kind, EventKind::EndScope) {
                    report_escape(graph, event, loan.lender, loan.origin, lesions);
                } else {
                    let operation = match event.kind {
                        EventKind::Read => "read",
                        EventKind::Move => "move",
                        EventKind::MutBorrow
                        | EventKind::ReserveBorrow
                        | EventKind::ActivateBorrow(_) => "mutably borrow",
                        _ => "write to",
                    };
                    let name = &graph.bindings[event.binding].name;
                    let (code, kind) = if loan.mutable {
                        ("E305", "mutably")
                    } else {
                        ("E304", "immutably")
                    };
                    let diagnostic = lesion(
                        code,
                        event.span,
                        format!("cannot {operation} `{name}` while it is {kind} borrowed"),
                        loan.origin,
                    );
                    if !matches!(event.kind, EventKind::ActivateBorrow(_))
                        || !lesions
                            .iter()
                            .rev()
                            .take_while(|prior| prior.span == event.span)
                            .any(|prior| {
                                prior.code == diagnostic.code
                                    && prior.message == diagnostic.message
                                    && prior.reckoning == diagnostic.reckoning
                            })
                    {
                        lesions.push(diagnostic);
                    }
                }
            }
        }
        EventKind::Uninitialized => {}
    }
}

fn active_loans(graph: &Graph, live: &Live, origins: &Origins) -> BTreeSet<usize> {
    let mut pending: Vec<_> = live
        .iter()
        .flat_map(|(binding, fields)| origins_at(origins, *binding, fields))
        .collect();
    let mut active = BTreeSet::new();
    while let Some(origin) = pending.pop() {
        if let Origin::Loan(id) = origin {
            if active.insert(id) {
                let loan = &graph.loans[id];
                pending.extend(origins_at(origins, loan.lender, &loan.fields));
            }
        }
    }
    active
}

fn inspect_escape(graph: &Graph, event: &Event, origins: &Origins, lesions: &mut Vec<Lesion>) {
    let mut pending: Vec<_> = origins_at(origins, event.binding, &event.fields).collect();
    let mut visited = BTreeSet::new();
    while let Some(value) = pending.pop() {
        if !visited.insert(value) {
            continue;
        }
        match value {
            Origin::Loan(id) => {
                let Loan {
                    lender,
                    origin,
                    indirect,
                    ref fields,
                    ..
                } = graph.loans[id];
                if indirect {
                    pending.extend(origins_at(origins, lender, fields));
                } else {
                    report_escape(graph, event, lender, origin, lesions);
                }
            }
            Origin::Parameter(id) => {
                if let Some(result) = &graph.result_region {
                    let input = graph.parameter_regions[id].as_deref();
                    if input != Some(result.as_str()) && input != Some("static") {
                        let parameter = &graph.bindings[id];
                        lesions.push(lesion(
                            "E306",
                            event.span,
                            format!(
                                "returning a borrow from `{}` requires lifetime `'{result}`",
                                parameter.name
                            ),
                            parameter.span,
                        ));
                    }
                }
            }
        }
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
    let lender = if name.is_empty() {
        "a temporary value".into()
    } else {
        format!("`{name}`")
    };
    lesions.push(lesion(
        "E306",
        event.span,
        format!("borrow of {lender} outlives its lender"),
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
