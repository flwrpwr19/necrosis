use std::collections::BTreeMap;
use std::fmt::Write;

use necrosis_diags::Span;
use necrosis_syntax::{BinOp, Expr, TokenDecl};

use crate::value::{evaluate, Environment, Value};
use crate::{Program, WebError};

pub(super) type Styles = BTreeMap<&'static str, String>;

#[derive(Default)]
pub(super) struct Sheet {
    base: String,
    queries: String,
    fallback: Option<String>,
    light: BTreeMap<String, String>,
    dark: BTreeMap<String, String>,
    classes: usize,
    transitioning: Vec<String>,
    guards: String,
    pub motion_spring: bool,
}

impl Sheet {
    pub fn new(media_query_fallback: bool) -> Self {
        Self {
            fallback: media_query_fallback.then(String::new),
            ..Self::default()
        }
    }

    pub fn class(
        &mut self,
        base: &Styles,
        queries: &[(WidthQuery, Styles)],
        viewport: bool,
        guarded: bool,
    ) -> Option<String> {
        if base.is_empty() && queries.is_empty() && !guarded {
            return None;
        }
        let class = format!("nc-{}", self.classes);
        self.classes += 1;
        rule(&mut self.base, &class, base, "");
        if base.contains_key("transition-duration")
            || queries
                .iter()
                .any(|(_, styles)| styles.contains_key("transition-duration"))
        {
            let _ = writeln!(
                self.base,
                ".{class} {{ transition-property: opacity, color, background-color; }}"
            );
            self.transitioning.push(class.clone());
        }
        for (query, styles) in queries {
            let _ = writeln!(self.queries, "@container {} {{", query.container());
            if viewport {
                if let Some(fallback) = &mut self.fallback {
                    query.fallback(fallback, &class, styles);
                }
            }
            rule(&mut self.queries, &class, styles, "  ");
            self.queries.push_str("}\n");
        }
        Some(class)
    }

    pub fn guard_rule(&mut self, class: &str, index: usize, styles: &Styles) {
        rule(
            &mut self.guards,
            &format!("{class}[data-nc-style-{index}]"),
            styles,
            "",
        );
    }

    pub fn finish(self) -> String {
        let mut css = String::from(
            "*, *::before, *::after { box-sizing: border-box; }\nbody { margin: 0; container-type: inline-size; }\nspan { display: inline-block; }\n[data-nc-overlay] > :not([data-nc-branch]), [data-nc-overlay] > [data-nc-branch] > * { grid-area: 1 / 1; }\n",
        );
        variables(&mut css, &self.light, "");
        if !self.dark.is_empty() {
            css.push_str("@media (prefers-color-scheme: dark) {\n");
            variables(&mut css, &self.dark, "  ");
            css.push_str("}\n");
        }
        css.push_str(&self.base);
        if self.motion_spring {
            css.push_str(crate::motion::SPRING_STYLES);
        }
        css.push_str(&self.queries);
        if let Some(fallback) = self.fallback.filter(|rules| !rules.is_empty()) {
            css.push_str("@supports not (container-type: inline-size) {\n");
            css.push_str(&fallback);
            css.push_str("}\n");
        }
        css.push_str(&self.guards);
        if !self.transitioning.is_empty() {
            css.push_str("@media (prefers-reduced-motion: reduce) {\n");
            for class in &self.transitioning {
                let _ = writeln!(css, "  .{class} {{ transition-duration: 0ms; }}");
            }
            css.push_str("}\n");
        }
        css
    }

    pub fn property(
        &mut self,
        program: &Program<'_>,
        name: &str,
        expr: &Expr,
        scope: &Environment,
        span: Span,
    ) -> Result<Styles, WebError> {
        let value = evaluate(program, expr, scope, span)?;
        self.value_styles(program, name, value, scope, span)
    }

    pub fn value_styles(
        &mut self,
        program: &Program<'_>,
        name: &str,
        value: Value,
        scope: &Environment,
        span: Span,
    ) -> Result<Styles, WebError> {
        if let Value::Token {
            declaration, base, ..
        } = value
        {
            let token = program
                .tokens
                .get(&crate::site(declaration))
                .ok_or_else(|| WebError::at(span, "missing checked CSS token"))?;
            if name == "font" {
                return self.token_font(program, declaration, token, *base, span);
            }
            let (property, light) = property(name, *base, span)?;
            let dark = token
                .variants
                .iter()
                .find(|variant| variant.name == "dark")
                .map(|variant| {
                    evaluate(program, &variant.value, scope, declaration)
                        .and_then(|value| property_value(name, value, span))
                })
                .transpose()?;
            return Ok(Styles::from([(
                property,
                self.token(declaration, token, "", light, dark),
            )]));
        }
        if name == "font" {
            return font(value, span);
        }
        Ok(Styles::from([property(name, value, span)?]))
    }

    pub fn text_style(
        &mut self,
        program: &Program<'_>,
        name: &str,
        span: Span,
    ) -> Result<Styles, WebError> {
        let (key, token) = program.token(name, span)?;
        let scope = Environment::default();
        let base = evaluate(program, &token.value, &scope, key)?;
        self.token_font(program, key, token, base, span)
    }

    fn token_font(
        &mut self,
        program: &Program<'_>,
        key: Span,
        token: &TokenDecl,
        base: Value,
        span: Span,
    ) -> Result<Styles, WebError> {
        let scope = Environment::default();
        let mut base = font(base, span)?;
        let dark = token
            .variants
            .iter()
            .find(|variant| variant.name == "dark")
            .map(|variant| {
                evaluate(program, &variant.value, &scope, key).and_then(|value| font(value, span))
            })
            .transpose()?
            .unwrap_or_default();
        for (property, value) in &mut base {
            *value = self.token(
                key,
                token,
                property,
                std::mem::take(value),
                dark.get(property).cloned(),
            );
        }
        for (property, value) in dark {
            if !base.contains_key(property) {
                base.insert(
                    property,
                    self.token(key, token, property, "inherit".into(), Some(value)),
                );
            }
        }
        Ok(base)
    }

    fn token(
        &mut self,
        key: Span,
        token: &TokenDecl,
        suffix: &str,
        light: String,
        dark: Option<String>,
    ) -> String {
        // The declaration site distinguishes a token from a shadowed token of the same name.
        let name = token
            .path
            .join("-")
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '-' {
                    ch
                } else {
                    '-'
                }
            })
            .collect::<String>();
        let tail = if suffix.is_empty() {
            String::new()
        } else {
            format!("-{suffix}")
        };
        let var = format!("--n-{name}-{}-{}{tail}", key.file.0, key.start);
        self.light.insert(var.clone(), light);
        if let Some(dark) = dark {
            self.dark.insert(var.clone(), dark);
        }
        format!("var({var})")
    }
}

fn rule(css: &mut String, class: &str, styles: &Styles, indent: &str) {
    if styles.is_empty() {
        return;
    }
    let _ = writeln!(css, "{indent}.{class} {{");
    for (key, value) in styles {
        let _ = writeln!(css, "{indent}  {key}: {value};");
    }
    let _ = writeln!(css, "{indent}}}");
}

fn variables(css: &mut String, styles: &BTreeMap<String, String>, indent: &str) {
    if !styles.is_empty() {
        let _ = writeln!(css, "{indent}:root {{");
        for (key, value) in styles {
            let _ = writeln!(css, "{indent}  {key}: {value};");
        }
        let _ = writeln!(css, "{indent}}}");
    }
}

fn font(value: Value, span: Span) -> Result<Styles, WebError> {
    let Value::Record(fields) = value else {
        return Err(WebError::at(span, "expected a static text style"));
    };
    fields
        .into_iter()
        .map(|(key, value)| {
            Ok(match (key.as_str(), value) {
                ("font", Value::String(value)) => ("font-family", quote(&value)),
                ("size", Value::Length(value)) => ("font-size", format!("{value}px")),
                ("weight", Value::Int(value)) => ("font-weight", value.to_string()),
                ("leading", Value::Float(value)) => ("line-height", value.to_string()),
                ("leading", Value::Int(value)) => ("line-height", value.to_string()),
                _ => return Err(WebError::at(span, "unsupported text-style field")),
            })
        })
        .collect()
}

fn quote(raw: &str) -> String {
    let mut quoted = String::from("\"");
    for ch in raw.chars() {
        if ch == '"' || ch == '\\' || ch == '<' || ch.is_control() {
            let _ = write!(quoted, "\\{:x} ", u32::from(ch));
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('"');
    quoted
}

fn property_value(name: &str, value: Value, span: Span) -> Result<String, WebError> {
    property(name, value, span).map(|(_, value)| value)
}

fn property(name: &str, value: Value, span: Span) -> Result<(&'static str, String), WebError> {
    let value = value.payload();
    if let Some(property) = crate::motion::css(name, &value) {
        return Ok(property);
    }
    Ok(match (name, value) {
        ("background", Value::Color(value)) => ("background-color", format!("#{value:06x}")),
        ("color", Value::Color(value)) => ("color", format!("#{value:06x}")),
        ("width", Value::Length(value)) => ("width", format!("{value}px")),
        ("height", Value::Length(value)) => ("height", format!("{value}px")),
        ("padding", Value::Length(value)) => ("padding", format!("{value}px")),
        ("radius", Value::Length(value)) => ("border-radius", format!("{value}px")),
        ("spacing", Value::Length(value)) => ("gap", format!("{value}px")),
        ("opacity", Value::Float(value)) => ("opacity", value.to_string()),
        ("transition", Value::Duration(value)) if value >= 0.0 => {
            ("transition-duration", format!("{value}ms"))
        }
        ("columns", Value::Int(value)) if value > 0 => (
            "grid-template-columns",
            format!("repeat({value}, minmax(0, 1fr))"),
        ),
        ("rows", Value::Int(value)) if value > 0 => (
            "grid-template-rows",
            format!("repeat({value}, minmax(0, 1fr))"),
        ),
        ("align", Value::String(value))
            if matches!(
                value.as_str(),
                "start" | "end" | "center" | "stretch" | "baseline"
            ) =>
        {
            ("align-items", value)
        }
        _ => {
            return Err(WebError::at(
                span,
                format!("unsupported static CSS value for `{name}`"),
            ))
        }
    })
}

#[derive(Clone, Copy)]
enum Comparison {
    Less,
    AtMost,
    Equal,
    AtLeast,
    Greater,
}

/// Width predicates in source order, preserving strict viewport boundaries.
#[derive(Clone)]
pub(super) struct WidthQuery(Vec<Vec<(Comparison, f64)>>);

impl WidthQuery {
    pub fn and(&self, other: &Self) -> Option<Self> {
        // Each alternative produces a legacy media rule. Bound the expansion
        // of conjunctions of disjunctions before allocating those rules.
        if self.0.len() * other.0.len() > 256 {
            return None;
        }
        let mut alternatives = Vec::new();
        for left in &self.0 {
            for right in &other.0 {
                let mut branch = left.clone();
                branch.extend(right);
                alternatives.push(branch);
            }
        }
        Some(Self(alternatives))
    }

    fn or(mut self, other: Self) -> Option<Self> {
        if self.0.len() + other.0.len() > 256 {
            return None;
        }
        self.0.extend(other.0);
        Some(self)
    }

    fn container(&self) -> String {
        self.0
            .iter()
            .map(|branch| {
                let condition = branch
                    .iter()
                    .map(|(comparison, value)| {
                        let operator = match comparison {
                            Comparison::Less => "<",
                            Comparison::AtMost => "<=",
                            Comparison::Equal => "=",
                            Comparison::AtLeast => ">=",
                            Comparison::Greater => ">",
                        };
                        format!("(width {operator} {value}px)")
                    })
                    .collect::<Vec<_>>()
                    .join(" and ");
                if self.0.len() > 1 && branch.len() > 1 {
                    format!("({condition})")
                } else {
                    condition
                }
            })
            .collect::<Vec<_>>()
            .join(" or ")
    }

    fn fallback(&self, css: &mut String, class: &str, styles: &Styles) {
        for branch in &self.0 {
            Self::fallback_branch(branch, css, class, styles);
        }
    }

    fn fallback_branch(
        branch: &[(Comparison, f64)],
        css: &mut String,
        class: &str,
        styles: &Styles,
    ) {
        // Nested media rules preserve conjunctions even when a strict bound
        // needs the legacy negated form.
        let mut indent = String::from("  ");
        for (comparison, value) in branch {
            let (prefix, property) = match comparison {
                Comparison::Less => ("not all and ", "min-width"),
                Comparison::AtMost => ("", "max-width"),
                Comparison::Equal => ("", "width"),
                Comparison::AtLeast => ("", "min-width"),
                Comparison::Greater => ("not all and ", "max-width"),
            };
            let _ = writeln!(css, "{indent}@media {prefix}({property}: {value}px) {{");
            indent.push_str("  ");
        }
        rule(css, class, styles, &indent);
        for _ in branch {
            indent.truncate(indent.len() - 2);
            let _ = writeln!(css, "{indent}}}");
        }
    }
}

pub(super) fn width_query(expr: &Expr) -> Option<WidthQuery> {
    let Expr::Binary(op, left, right) = expr else {
        return None;
    };
    if *op == BinOp::And {
        return width_query(left)?.and(&width_query(right)?);
    }
    if *op == BinOp::Or {
        return width_query(left)?.or(width_query(right)?);
    }
    let bound = |name: &str, value: f64, unit: &str| {
        (name == "width" && unit == "px" && value.is_finite()).then_some(value)
    };
    let (value, reversed) = match (left.as_ref(), right.as_ref()) {
        (Expr::Ident(name), Expr::Length(value, unit)) => (bound(name, *value, unit)?, false),
        (Expr::Length(value, unit), Expr::Ident(name)) => (bound(name, *value, unit)?, true),
        _ => return None,
    };
    let comparison = match (*op, reversed) {
        (BinOp::Lt, false) | (BinOp::Gt, true) => Comparison::Less,
        (BinOp::Le, false) | (BinOp::Ge, true) => Comparison::AtMost,
        (BinOp::Eq, _) => Comparison::Equal,
        (BinOp::Ge, false) | (BinOp::Le, true) => Comparison::AtLeast,
        (BinOp::Gt, false) | (BinOp::Lt, true) => Comparison::Greater,
        _ => return None,
    };
    Some(WidthQuery(vec![vec![(comparison, value)]]))
}
