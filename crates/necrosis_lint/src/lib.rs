//! Design diagnostics for checked Necrosis source.

use std::collections::HashMap;

use necrosis_diags::{Lesion, Severity, Span};
use necrosis_resolve::{Resolved, Target};
use necrosis_syntax::{ElementExpr, Expr, SurfaceBody, SurfaceItem, TomeItem};

type Widgets<'a> = HashMap<(u32, u32, u32, &'a str), &'static str>;

fn site(span: Span, name: &str) -> (u32, u32, u32, &str) {
    (span.file.0, span.start, span.end, name)
}

/// Check source for missing and statically blank accessible widget labels.
#[must_use]
pub fn inspect(resolved: &Resolved, strict: bool) -> Vec<Lesion> {
    let widgets: Widgets<'_> = resolved
        .references
        .iter()
        .filter_map(
            |reference| match (&reference.target, reference.path.as_slice()) {
                (Target::Builtin(name @ ("Input" | "Button" | "Dialog")), [alias]) => {
                    Some((site(reference.span, alias), *name))
                }
                _ => None,
            },
        )
        .collect();
    let severity = if strict {
        Severity::Error
    } else {
        Severity::Warning
    };
    let mut lesions = Vec::new();
    for (file, parsed) in &resolved.tomes {
        if resolved.is_bundled_std(*file) {
            continue;
        }
        for item in &parsed.tome.items {
            let mut declaration = &item.node;
            while let TomeItem::Expose(exposed) = declaration {
                declaration = &exposed.node;
            }
            if let TomeItem::Surface(surface) = declaration {
                labels(&surface.body, &widgets, severity, &mut lesions);
            }
        }
    }
    lesions
}

fn labels(
    body: &SurfaceBody,
    widgets: &Widgets<'_>,
    severity: Severity,
    lesions: &mut Vec<Lesion>,
) {
    for item in &body.items {
        let child = match &item.node {
            SurfaceItem::Element(element) => {
                if let Some(&name) = widgets.get(&site(item.span, &element.name)) {
                    if missing_label(element, name) {
                        lesions.push(Lesion {
                            severity,
                            code: "W8002".into(),
                            span: item.span,
                            message: format!("{name} requires a nonempty label"),
                            cause: None,
                            reckoning: Vec::new(),
                            prognosis: Some("provide a nonempty label: argument".into()),
                        });
                    }
                }
                element.body.as_ref()
            }
            SurfaceItem::When(when) => Some(&when.body),
            SurfaceItem::Ambient(ambient) => Some(&ambient.body),
            _ => None,
        };
        if let Some(child) = child {
            labels(child, widgets, severity, lesions);
        }
    }
}

fn missing_label(element: &ElementExpr, name: &str) -> bool {
    let argument = element.args.iter().find_map(|arg| match arg {
        Expr::NamedArgument(key, value) if key == "label" => Some(value.as_ref()),
        Expr::NamedArgument(..) => None,
        value if name != "Input" => Some(value),
        _ => None,
    });
    let property = element.body.as_ref().and_then(|body| {
        body.items.iter().rev().find_map(|item| match &item.node {
            SurfaceItem::Property(property) if property.path == ["label"] => Some(&property.value),
            _ => None,
        })
    });
    match property.or(argument) {
        None => true,
        Some(Expr::Str(label)) => label.trim().is_empty(),
        Some(_) => false,
    }
}
