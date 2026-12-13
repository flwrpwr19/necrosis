//! Design diagnostics for checked Necrosis source.

use std::collections::BTreeMap;

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_resolve::{Resolved, Target};
use necrosis_syntax::{ElementExpr, Expr, SurfaceBody, SurfaceItem, TokenDecl, TomeItem};

mod rules;

pub use rules::contrast_ratio;

type Site = (u32, u32, u32);

fn site(span: Span) -> Site {
    (span.file.0, span.start, span.end)
}

#[derive(Clone, Copy)]
struct Property<'a> {
    value: &'a Expr,
    span: Span,
}

type Properties<'a> = BTreeMap<&'a str, Property<'a>>;

fn declaration(item: &TomeItem) -> &TomeItem {
    match item {
        TomeItem::Expose(exposed) => declaration(&exposed.node),
        other => other,
    }
}

struct Design<'a> {
    resolved: &'a Resolved,
    tokens: BTreeMap<Site, &'a TokenDecl>,
    names: BTreeMap<(Site, &'a str), Target>,
    severity: Severity,
    lesions: Vec<Lesion>,
}

/// Check resolved source for design and accessibility findings.
#[must_use]
pub fn inspect(resolved: &Resolved, strict: bool) -> Vec<Lesion> {
    let mut design = Design {
        resolved,
        tokens: resolved
            .tomes
            .iter()
            .flat_map(|(_, parsed)| &parsed.tome.items)
            .filter_map(|item| match declaration(&item.node) {
                TomeItem::Token(token) => Some((site(item.span), token)),
                _ => None,
            })
            .collect(),
        names: resolved
            .references
            .iter()
            .filter_map(|reference| match reference.path.as_slice() {
                [name] => Some(((site(reference.span), name.as_str()), reference.target)),
                _ => None,
            })
            .collect(),
        severity: if strict {
            Severity::Error
        } else {
            Severity::Warning
        },
        lesions: Vec::new(),
    };
    for (file, parsed) in &resolved.tomes {
        if resolved.is_bundled_std(*file) {
            continue;
        }
        for item in &parsed.tome.items {
            if let TomeItem::Surface(surface) = declaration(&item.node) {
                design.body(&surface.body, rules::Colors::default());
            }
        }
    }
    design.lesions.sort_by(|a, b| {
        (site(a.span), a.code.as_str(), a.message.as_str()).cmp(&(
            site(b.span),
            b.code.as_str(),
            b.message.as_str(),
        ))
    });
    design
        .lesions
        .dedup_by(|a, b| a.span == b.span && a.code == b.code && a.message == b.message);
    design.lesions
}

impl<'a> Design<'a> {
    fn finding(
        &mut self,
        code: &str,
        span: Span,
        message: String,
        prognosis: Option<String>,
        reckoning: Vec<Span>,
    ) {
        self.lesions.push(Lesion {
            severity: self.severity,
            code: code.into(),
            span,
            message,
            cause: None,
            reckoning,
            prognosis,
        });
    }

    fn body(&mut self, body: &'a SurfaceBody, colors: rules::Colors<'a>) {
        let mut properties = Properties::new();
        self.properties(body, &mut properties);
        self.children(body, self.inherit(colors, &properties, None));
    }

    fn children(&mut self, body: &'a SurfaceBody, colors: rules::Colors<'a>) {
        for item in &body.items {
            match &item.node {
                SurfaceItem::Element(element) => self.element(element, item.span, colors),
                SurfaceItem::When(when) => self.body(&when.body, colors),
                SurfaceItem::Ambient(ambient) => self.body(&ambient.body, colors),
                _ => {}
            }
        }
    }

    fn element(&mut self, element: &'a ElementExpr, span: Span, inherited: rules::Colors<'a>) {
        let builtin = match self.names.get(&(site(span), element.name.as_str())) {
            Some(Target::Builtin(name)) => Some(*name),
            _ => None,
        };
        let mut properties = Properties::new();
        if let Some(name) = builtin {
            for argument in &element.args {
                match argument {
                    Expr::NamedArgument(key, value) => {
                        self.insert(&mut properties, key, value, span);
                    }
                    value if matches!(name, "Button" | "Dialog") => {
                        properties.insert("label", Property { value, span });
                    }
                    _ => {}
                }
            }
        }
        if let Some(body) = &element.body {
            self.properties(body, &mut properties);
        }
        let colors = self.inherit(
            inherited,
            &properties,
            element.style.as_deref().map(|style| (element.span, style)),
        );
        if let Some(name @ ("Button" | "Input" | "Dialog")) = builtin {
            if properties.get("label").map_or(
                true,
                |label| matches!(label.value, Expr::Str(value) if value.trim().is_empty()),
            ) {
                self.finding(
                    "W8002",
                    span,
                    format!("{name} requires a nonempty label"),
                    Some("provide a nonempty label: argument".into()),
                    Vec::new(),
                );
            }
            if name != "Dialog" {
                self.hit_target(name, span, &properties);
            }
        }
        if matches!(builtin, Some("Text" | "Button" | "Input" | "Dialog")) {
            self.contrast(colors, span);
        }
        if let Some(body) = &element.body {
            self.children(body, colors);
        }
    }

    fn properties(&mut self, body: &'a SurfaceBody, properties: &mut Properties<'a>) {
        for item in &body.items {
            if let SurfaceItem::Property(property) = &item.node {
                if let [name] = property.path.as_slice() {
                    self.insert(properties, name, &property.value, item.span);
                }
            }
        }
    }

    fn insert(
        &mut self,
        properties: &mut Properties<'a>,
        key: &'a str,
        value: &'a Expr,
        span: Span,
    ) {
        self.raw_literal(key, value, span);
        properties.insert(key, Property { value, span });
    }
}
