use std::collections::BTreeMap;

use necrosis_diags::{nearby_name, FileId, Span};

use super::{Reference, Resolved, Scope, SymbolKind, Target};

impl Resolved {
    fn is_token(&self, target: Target) -> bool {
        matches!(target, Target::Symbol(id)
            if self.definitions[id.0].kind == Some(SymbolKind::Token))
    }

    fn imported_tokens(&self, file: FileId) -> BTreeMap<&str, Vec<Target>> {
        let mut imported = BTreeMap::<&str, Vec<Target>>::new();
        for (_, target) in self.imports.get(&file.0).into_iter().flatten() {
            if let Target::Module(file) = *target {
                for (path, &target) in self.exports(file) {
                    if self.is_token(target) {
                        let targets = imported.entry(path).or_default();
                        if !targets.contains(&target) {
                            targets.push(target);
                        }
                    }
                }
            }
        }
        imported
    }

    fn theme_exports(&self) -> Option<&BTreeMap<String, Target>> {
        self.bundled_std
            .get("theme")
            .map(|&file| self.exports(file))
    }

    fn default_tokens(&self) -> impl Iterator<Item = (&str, Target)> {
        self.theme_exports()
            .into_iter()
            .flatten()
            .filter_map(|(path, &target)| self.is_token(target).then_some((path.as_str(), target)))
    }

    /// Token paths which can resolve unambiguously from this tome.
    #[must_use]
    pub fn visible_tokens(&self, file: FileId) -> BTreeMap<&str, Target> {
        let imported = self.imported_tokens(file);
        let mut tokens: BTreeMap<_, _> = self
            .default_tokens()
            .filter(|(path, _)| !imported.contains_key(path))
            .chain(
                imported
                    .iter()
                    .filter_map(|(&path, targets)| match targets.as_slice() {
                        [target] => Some((path, *target)),
                        _ => None,
                    }),
            )
            .collect();
        // Declarations were registered in source order. The first declaration
        // owns the binding even while a duplicate-name error is present.
        for (id, definition) in self.definitions.iter().enumerate().rev() {
            if definition.kind == Some(SymbolKind::Token) && definition.span.file == file {
                tokens.insert(
                    definition.name.as_str(),
                    Target::Symbol(crate::SymbolId(id)),
                );
            }
        }
        tokens
    }
}

impl Scope<'_> {
    pub(super) fn design_token(&mut self, name: &str, span: Span) {
        let key = format!("token.{name}");
        let local = &self.tables[&self.file.0];
        let is_token = |target| self.result.is_token(target);
        let imported = self.result.imported_tokens(self.file);
        let local_token = local.get(&key).filter(|binding| is_token(binding.target));
        let target = local_token.map(|binding| binding.target).or_else(|| {
            match imported.get(key.as_str()).map(Vec::as_slice) {
                Some([target]) => Some(*target),
                None => self
                    .result
                    .theme_exports()
                    .and_then(|exports| exports.get(&key))
                    .copied()
                    .filter(|&target| is_token(target)),
                _ => None,
            }
        });
        if let Some(target) = target {
            self.result.references.push(Reference {
                path: vec![key],
                span,
                target,
            });
            return;
        }
        if let Some(targets) = imported.get(key.as_str()) {
            let reckoning = targets
                .iter()
                .filter_map(|target| match target {
                    Target::Symbol(id) => Some(self.result.definitions[id.0].span),
                    _ => None,
                })
                .collect();
            self.result.lesion(
                "E404",
                span,
                format!("ambiguous token `token.{name}`"),
                reckoning,
            );
            return;
        }
        let candidates = local
            .iter()
            .filter_map(|(path, binding)| is_token(binding.target).then_some(path.as_str()))
            .chain(
                imported
                    .iter()
                    .filter_map(|(&path, targets)| (targets.len() == 1).then_some(path)),
            )
            .chain(
                self.result
                    .default_tokens()
                    .filter_map(|(path, _)| (!imported.contains_key(path)).then_some(path)),
            );
        let closest = nearby_name(&key, candidates).map(|path| format!("did you mean `{path}`?"));
        self.result.lesion(
            "E404",
            span,
            format!("unknown token `token.{name}`"),
            Vec::new(),
        );
        if let Some(lesion) = self.result.lesions.last_mut() {
            lesion.prognosis = closest;
        }
    }
}
