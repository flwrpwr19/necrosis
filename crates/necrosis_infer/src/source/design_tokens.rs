use std::collections::{BTreeMap, BTreeSet};

use necrosis_diags::Span;
use necrosis_resolve::{SymbolId, Target};
use necrosis_syntax::{Expr, TokenDecl};

use super::{site, Checker, Ty};

/// Literal properties from a checked text style token.
#[derive(Debug, Clone)]
pub struct TextStyle {
    pub base: BTreeMap<String, Expr>,
    pub appearances: BTreeMap<String, BTreeMap<String, Expr>>,
}

fn style_fields(value: &Expr) -> Option<BTreeMap<String, Expr>> {
    match value {
        Expr::Record(fields) => Some(fields.iter().cloned().collect()),
        _ => None,
    }
}

impl Checker<'_> {
    fn design_token_symbol(&self, name: &str, span: Span) -> Option<SymbolId> {
        let Target::Symbol(id) = self.target(&[format!("token.{name}")], span)? else {
            return None;
        };
        Some(id)
    }

    pub(super) fn design_token_type(&self, name: &str, span: Span) -> Option<Ty> {
        self.globals
            .get(&self.design_token_symbol(name, span)?.0)
            .cloned()
    }

    pub(super) fn check_element_style(&mut self, name: &str, span: Span) {
        let Some(id) = self.design_token_symbol(name, span) else {
            return;
        };
        let actual = self.globals.get(&id.0).cloned();
        if self.check_pair(Some(&Ty::TextStyle), actual.as_ref(), span, None) {
            self.element_styles.insert(site(span), id);
        }
    }

    pub(super) fn check_design_token(&mut self, token: &TokenDecl, span: Span) {
        let Some(id) = self.declaration(&format!("token.{}", token.path.join(".")), span) else {
            return;
        };
        let Some(expected) = self.globals.get(&id.0).cloned() else {
            return;
        };
        if !matches!(
            expected,
            Ty::Color | Ty::Length | Ty::Duration | Ty::TextStyle
        ) {
            self.type_error(
                token.span,
                format!("`{expected}` is not a design token tissue"),
                None,
            );
            return;
        }
        let before = self.lesions.len();
        self.design_token_value(&expected, &token.value, token.span);
        let mut seen = BTreeSet::new();
        for variant in &token.variants {
            if !seen.insert(variant.name.as_str()) {
                self.type_error(
                    variant.span,
                    format!("duplicate appearance variant `{}`", variant.name),
                    None,
                );
            }
            self.design_token_value(&expected, &variant.value, variant.span);
        }
        if expected == Ty::TextStyle && self.lesions.len() == before {
            let Some(base) = style_fields(&token.value) else {
                return;
            };
            let appearances = token
                .variants
                .iter()
                .map(|variant| {
                    style_fields(&variant.value).map(|fields| (variant.name.clone(), fields))
                })
                .collect::<Option<_>>();
            if let Some(appearances) = appearances {
                self.text_styles
                    .insert(id.0, TextStyle { base, appearances });
            }
        }
    }

    fn design_token_value(&mut self, expected: &Ty, value: &Expr, span: Span) {
        if let (Ty::TextStyle, Expr::Record(fields)) = (expected, value) {
            let mut seen = BTreeSet::new();
            for (field, value) in fields {
                if !seen.insert(field.as_str()) {
                    self.type_error(span, format!("duplicate text style field `{field}`"), None);
                    continue;
                }
                let tissue = match field.as_str() {
                    "font" => Ty::Str,
                    "size" => Ty::Length,
                    "weight" => Ty::Int,
                    "leading" if matches!(value, Expr::Int(_)) => Ty::Int,
                    "leading" => Ty::Float,
                    _ => {
                        self.type_error(span, format!("unknown text style field `{field}`"), None);
                        continue;
                    }
                };
                self.design_token_value(&tissue, value, span);
            }
        } else if matches!(
            value,
            Expr::Int(_)
                | Expr::Float(_)
                | Expr::Color(_)
                | Expr::Length(..)
                | Expr::Duration(..)
                | Expr::Bool(_)
                | Expr::Char(_)
                | Expr::Str(_)
        ) {
            let actual = self.expr(value, span, None);
            self.check_pair(Some(expected), actual.as_ref(), span, None);
        } else {
            self.type_error(
                span,
                format!("design token value must be a literal of tissue `{expected}`"),
                None,
            );
        }
    }
}
