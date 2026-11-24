//! Pattern-matrix usefulness with witnesses for finite constructor sets and
//! open literal domains.

/// A constructor with the tissues of its arguments.
pub type Constructor<Tag, Ty> = (Tag, Vec<Ty>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern<Tag, Ty> {
    Wild(Ty),
    Constructor(Tag, Vec<Self>),
}

type Row<Tag, Ty> = Vec<Pattern<Tag, Ty>>;

/// The matrix of arms already covered by a match.
pub struct Coverage<Tag, Ty> {
    rows: Vec<Row<Tag, Ty>>,
    fuel: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Usefulness<Tag, Ty> {
    Covered,
    Uncovered(Pattern<Tag, Ty>),
    Inconclusive,
}

impl<Tag: Clone + Eq, Ty: Clone + Eq> Coverage<Tag, Ty> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            fuel: 100_000,
        }
    }

    pub fn add(&mut self, pattern: Pattern<Tag, Ty>) {
        self.rows.push(vec![pattern]);
    }

    /// Finite domains return their complete constructor sets. Open domains,
    /// including integer and string literals, return `None`. When an open
    /// column contains explicit literals, `fresh_literal` can supply a
    /// representative distinct from the listed literals.
    pub fn test(
        &mut self,
        tissue: Ty,
        pattern: Pattern<Tag, Ty>,
        domain: impl Fn(&Ty) -> Option<Vec<Constructor<Tag, Ty>>>,
        fresh_literal: impl Fn(&Ty, &[&Tag]) -> Option<Tag>,
    ) -> Usefulness<Tag, Ty> {
        let mut searcher = Searcher {
            domain: &domain,
            fresh_literal: &fresh_literal,
            fuel: self.fuel,
        };
        let result = searcher.search(&self.rows, &[pattern], &[tissue], 0);
        self.fuel = searcher.fuel;
        match result {
            Ok(Some(mut witness)) => Usefulness::Uncovered(witness.remove(0)),
            Ok(None) => Usefulness::Covered,
            Err(()) => Usefulness::Inconclusive,
        }
    }
}

impl<Tag: Clone + Eq, Ty: Clone + Eq> Default for Coverage<Tag, Ty> {
    fn default() -> Self {
        Self::new()
    }
}

type Search<Tag, Ty> = Result<Option<Row<Tag, Ty>>, ()>;

struct Searcher<'a, Domain, Fresh> {
    domain: &'a Domain,
    fresh_literal: &'a Fresh,
    fuel: usize,
}

impl<Domain, Fresh> Searcher<'_, Domain, Fresh> {
    // A repeated tissue on one path requires an infinite value. Try alternate
    // constructors for a finite value, including recursive types with a base.
    fn inhabited<Tag, Ty: Clone + Eq>(
        &mut self,
        tissue: &Ty,
        path: &mut Vec<Ty>,
    ) -> Result<bool, ()>
    where
        Domain: Fn(&Ty) -> Option<Vec<Constructor<Tag, Ty>>>,
    {
        self.fuel = self.fuel.checked_sub(1).ok_or(())?;
        if path.contains(tissue) {
            return Ok(false);
        }
        if path.len() >= 48 {
            return Err(());
        }
        let Some(constructors) = (self.domain)(tissue) else {
            return Ok(true);
        };
        if constructors.iter().any(|(_, fields)| fields.is_empty()) {
            return Ok(true);
        }
        path.push(tissue.clone());
        for (_, fields) in constructors {
            if self.inhabited_fields(&fields, path)? {
                path.pop();
                return Ok(true);
            }
        }
        path.pop();
        Ok(false)
    }

    fn inhabited_fields<Tag, Ty: Clone + Eq>(
        &mut self,
        fields: &[Ty],
        path: &mut Vec<Ty>,
    ) -> Result<bool, ()>
    where
        Domain: Fn(&Ty) -> Option<Vec<Constructor<Tag, Ty>>>,
    {
        for field in fields {
            if !self.inhabited(field, path)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn viable_constructors<Tag, Ty: Clone + Eq>(
        &mut self,
        items: Vec<Constructor<Tag, Ty>>,
        contains: impl Fn(&Tag) -> bool,
    ) -> Result<Vec<Constructor<Tag, Ty>>, ()>
    where
        Domain: Fn(&Ty) -> Option<Vec<Constructor<Tag, Ty>>>,
    {
        // Only absent constructors can generate wildcard payload witnesses.
        // Check those payloads can actually be inhabited.
        let mut viable = Vec::with_capacity(items.len());
        for (tag, fields) in items {
            if contains(&tag) || self.inhabited_fields(&fields, &mut Vec::new())? {
                viable.push((tag, fields));
            }
        }
        Ok(viable)
    }

    fn search<Tag: Clone + Eq, Ty: Clone + Eq>(
        &mut self,
        matrix: &[Row<Tag, Ty>],
        query: &[Pattern<Tag, Ty>],
        types: &[Ty],
        depth: usize,
    ) -> Search<Tag, Ty>
    where
        Domain: Fn(&Ty) -> Option<Vec<Constructor<Tag, Ty>>>,
        Fresh: Fn(&Ty, &[&Tag]) -> Option<Tag>,
    {
        self.fuel = self
            .fuel
            .checked_sub(matrix.len().saturating_mul(query.len()).saturating_add(1))
            .ok_or(())?;
        if depth >= 192 {
            return Err(());
        }
        let all_wild =
            |row: &[Pattern<Tag, Ty>]| row.iter().all(|pat| matches!(pat, Pattern::Wild(_)));
        if matrix.iter().any(|row| all_wild(row)) {
            return Ok(None);
        }
        let Some((first, tail)) = query.split_first() else {
            return Ok(Some(Vec::new()));
        };
        let (tissue, tail_types) = types.split_first().expect("one type per matrix column");
        let mut constructors = (self.domain)(tissue);
        let search_constructor =
            |searcher: &mut Self, tag: &Tag, args: &[Ty], children: &[Pattern<Tag, Ty>]| {
                let mut specialized = Vec::new();
                for row in matrix {
                    let (head, rest) = row.split_first().expect("matrix columns align with query");
                    let mut row = match head {
                        Pattern::Wild(_) => wilds(args),
                        Pattern::Constructor(found, parts) if found == tag => parts.clone(),
                        Pattern::Constructor(..) => continue,
                    };
                    row.extend_from_slice(rest);
                    specialized.push(row);
                }
                let columns = [children, tail].concat();
                let column_types = [args, tail_types].concat();
                let Some(mut witness) =
                    searcher.search(&specialized, &columns, &column_types, depth + 1)?
                else {
                    return Ok(None);
                };
                let remainder = witness.split_off(args.len());
                let first = Pattern::Constructor(tag.clone(), witness);
                Ok(Some(std::iter::once(first).chain(remainder).collect()))
            };
        if let Pattern::Constructor(tag, children) = first {
            // Literal constructors have no fields and need not be listed in an
            // open domain. Other constructors are validated by the type checker.
            let fields = constructors
                .as_ref()
                .and_then(|items| items.iter().find(|(item, _)| item == tag))
                .map_or(&[][..], |(_, fields)| fields);
            if fields.len() != children.len() {
                return Err(());
            }
            return search_constructor(self, tag, fields, children);
        }
        // A completely unconstrained sub-column does not need to expand
        // recursive types. Keep its tissue in the witness for the diagnostic.
        let contains = |tag: &Tag| {
            matrix
                .iter()
                .any(|row| matches!(&row[0], Pattern::Constructor(found, _) if found == tag))
        };
        if let Some(items) = constructors.as_mut() {
            *items = self.viable_constructors(std::mem::take(items), contains)?;
        }
        if let Some(items) = constructors
            .as_ref()
            .filter(|items| items.iter().all(|(tag, _)| contains(tag)))
        {
            for (tag, fields) in items {
                if let Some(witness) = search_constructor(self, tag, fields, &wilds(fields))? {
                    return Ok(Some(witness));
                }
            }
            return Ok(None);
        }
        let default_rows: Vec<_> = matrix
            .iter()
            .filter(|row| matches!(row[0], Pattern::Wild(_)))
            .map(|row| row[1..].to_vec())
            .collect();
        let Some(witness) = self.search(&default_rows, tail, tail_types, depth + 1)? else {
            return Ok(None);
        };
        let head = if let Some(constructors) = constructors {
            let (tag, fields) = constructors
                .into_iter()
                .find(|(tag, _)| !contains(tag))
                .ok_or(())?;
            Pattern::Constructor(tag, wilds(&fields))
        } else {
            let seen: Vec<_> = matrix
                .iter()
                .filter_map(|row| match &row[0] {
                    Pattern::Constructor(tag, _) => Some(tag),
                    Pattern::Wild(_) => None,
                })
                .collect();
            if seen.is_empty() {
                first.clone()
            } else {
                let tag = (self.fresh_literal)(tissue, &seen).ok_or(())?;
                Pattern::Constructor(tag, Vec::new())
            }
        };
        Ok(Some(std::iter::once(head).chain(witness).collect()))
    }
}

fn wilds<Tag, Ty: Clone>(types: &[Ty]) -> Row<Tag, Ty> {
    types.iter().cloned().map(Pattern::Wild).collect()
}
