use std::collections::BTreeMap;

use necrosis_diags::{nearby_name, Span};

use super::{Reference, Scope, SymbolKind, Target};

impl Scope<'_> {
    pub(super) fn design_token(&mut self, name: &str, span: Span) {
        let key = format!("token.{name}");
        let local = &self.tables[&self.file.0];
        let is_token = |target| {
            matches!(target, Target::Symbol(id)
            if self.result.definitions[id.0].kind == Some(SymbolKind::Token))
        };
        let defaults = self
            .result
            .bundled_std
            .get("theme")
            .and_then(|file| self.tables.get(&file.0));
        let mut imported = BTreeMap::<&str, Vec<Target>>::new();
        for entry in local.values() {
            if let Target::Module(file) = entry.target {
                for (path, binding) in self.tables.get(&file.0).into_iter().flatten() {
                    if binding.exported && is_token(binding.target) {
                        let targets = imported.entry(path).or_default();
                        if !targets.contains(&binding.target) {
                            targets.push(binding.target);
                        }
                    }
                }
            }
        }
        let local_token = local.get(&key).filter(|binding| is_token(binding.target));
        let target = local_token.map(|binding| binding.target).or_else(|| {
            match imported.get(key.as_str()).map(Vec::as_slice) {
                Some([target]) => Some(*target),
                None => defaults
                    .and_then(|table| table.get(&key))
                    .filter(|binding| binding.exported && is_token(binding.target))
                    .map(|binding| binding.target),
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
                defaults
                    .into_iter()
                    .flatten()
                    .filter_map(|(path, binding)| {
                        (binding.exported
                            && is_token(binding.target)
                            && !imported.contains_key(path.as_str()))
                        .then_some(path.as_str())
                    }),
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
