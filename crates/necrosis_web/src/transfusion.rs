//! Reuse checked inputs when an edit only replaces typed style literals.

use std::collections::BTreeMap;

use necrosis_diags::Span;
use necrosis_syntax::{Expr, SurfaceBody, SurfaceItem, TokenDecl, Tome, TomeItem};

use crate::{site, Site};

#[derive(Default)]
pub(super) struct Styles {
    properties: BTreeMap<Site, Expr>,
    tokens: BTreeMap<Site, TokenDecl>,
}

impl Styles {
    pub fn property<'a>(&'a self, span: Span, original: &'a Expr) -> &'a Expr {
        self.properties.get(&site(span)).unwrap_or(original)
    }

    pub fn token<'a>(&'a self, span: Span, original: &'a TokenDecl) -> &'a TokenDecl {
        self.tokens.get(&site(span)).unwrap_or(original)
    }

    pub fn update(&mut self, old: &Tome, old_text: &str, new: &Tome, new_text: &str) -> bool {
        let old = candidates(old);
        let new = candidates(new);
        let Some(outside_old) = outside(&old, old_text) else {
            return false;
        };
        if old.len() != new.len() || Some(outside_old) != outside(&new, new_text) {
            return false;
        }
        if !old.iter().zip(&new).all(|(old, new)| old.compatible(new)) {
            return false;
        }
        for (old, new) in old.iter().zip(new) {
            let key = site(old.span);
            match new.kind {
                Kind::Property(_, value) => {
                    self.properties.insert(key, value.clone());
                }
                Kind::Token(token) => {
                    self.tokens.insert(key, token.clone());
                }
            }
        }
        true
    }
}

struct Candidate<'a> {
    span: Span,
    kind: Kind<'a>,
}

enum Kind<'a> {
    Property(&'a [String], &'a Expr),
    Token(&'a TokenDecl),
}

impl Candidate<'_> {
    fn compatible(&self, other: &Self) -> bool {
        match (&self.kind, &other.kind) {
            (Kind::Property(left, original), Kind::Property(right, next)) => {
                left == right && same_literal_shape(original, next)
            }
            (Kind::Token(original), Kind::Token(next)) => {
                original.path == next.path
                    && original.ty == next.ty
                    && same_literal_shape(&original.value, &next.value)
                    && original.variants.len() == next.variants.len()
                    && original
                        .variants
                        .iter()
                        .zip(&next.variants)
                        .all(|(old, new)| {
                            old.name == new.name && same_literal_shape(&old.value, &new.value)
                        })
            }
            _ => false,
        }
    }
}

fn candidates(tome: &Tome) -> Vec<Candidate<'_>> {
    let mut styles = Vec::new();
    for item in &tome.items {
        let mut node = &item.node;
        while let TomeItem::Expose(inner) = node {
            node = &inner.node;
        }
        match node {
            TomeItem::Token(token) => styles.push(Candidate {
                span: token.span,
                kind: Kind::Token(token),
            }),
            TomeItem::Surface(surface) => properties(&surface.body, &mut styles),
            _ => {}
        }
    }
    styles
}

fn properties<'a>(body: &'a SurfaceBody, styles: &mut Vec<Candidate<'a>>) {
    for item in &body.items {
        match &item.node {
            SurfaceItem::Property(property)
                if matches!(property.path.as_slice(), [name] if matches!(name.as_str(),
                    "background" | "color" | "width" | "height" | "padding" | "radius" |
                    "spacing" | "opacity" | "transition" | "columns" | "rows" | "align" | "font"))
                    && same_literal_shape(&property.value, &property.value) =>
            {
                styles.push(Candidate {
                    span: item.span,
                    kind: Kind::Property(&property.path, &property.value),
                });
            }
            SurfaceItem::Element(element) => {
                if let Some(body) = &element.body {
                    properties(body, styles);
                }
            }
            SurfaceItem::Ambient(ambient) => properties(&ambient.body, styles),
            SurfaceItem::When(when) => properties(&when.body, styles),
            _ => {}
        }
    }
}

fn outside<'a>(styles: &[Candidate<'_>], text: &'a str) -> Option<Vec<&'a str>> {
    let mut start = 0;
    let mut surrounding = Vec::new();
    for style in styles {
        surrounding.push(text.get(start..style.span.start as usize)?);
        start = style.span.end as usize;
    }
    surrounding.push(text.get(start..)?);
    Some(surrounding)
}

fn same_literal_shape(old: &Expr, new: &Expr) -> bool {
    match (old, new) {
        (Expr::Color(_), Expr::Color(_))
        | (Expr::Int(_), Expr::Int(_))
        | (Expr::Float(_), Expr::Float(_)) => true,
        (Expr::Length(_, left), Expr::Length(_, right))
        | (Expr::Duration(_, left), Expr::Duration(_, right)) => left == right,
        (Expr::Str(left), Expr::Str(right)) => {
            // Strings with interpolation may introduce new name references.
            !left.contains(['{', '}']) && !right.contains(['{', '}'])
        }
        (Expr::Record(left), Expr::Record(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|((name, old), (key, new))| name == key && same_literal_shape(old, new))
        }
        _ => false,
    }
}
