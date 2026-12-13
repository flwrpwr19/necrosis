use std::collections::BTreeSet;

use necrosis_diags::Span;
use necrosis_resolve::Target;
use necrosis_syntax::{Expr, TokenDecl};

use super::{site, Design, Properties, Property};

const MINIMUM_TARGET_PX: f64 = 44.0;

#[derive(Clone, Copy, Default)]
pub(super) struct Colors<'a> {
    foreground: Option<Property<'a>>,
    background: Option<Property<'a>>,
    font: Option<&'a TokenDecl>,
}

impl<'a> Colors<'a> {
    pub(super) fn overridden(self, properties: &Properties<'a>) -> Self {
        Self {
            foreground: properties.get("color").copied().or(self.foreground),
            background: properties.get("background").copied().or(self.background),
            font: self.font,
        }
    }
}

impl<'a> Design<'a> {
    fn token(&self, value: Property<'a>) -> Option<&'a TokenDecl> {
        self.named_token(value.span, &value.value.design_token_name()?)
    }

    pub(super) fn named_token(&self, span: Span, name: &str) -> Option<&'a TokenDecl> {
        let key = format!("token.{name}");
        let Target::Symbol(id) = self.names.get(&(site(span), key.as_str()))? else {
            return None;
        };
        self.tokens
            .get(&site(self.resolved.definitions[id.0].span))
            .copied()
    }

    fn static_value(&self, property: Property<'a>) -> &'a Expr {
        self.token(property)
            .map_or(property.value, |token| &token.value)
    }

    pub(super) fn hit_target(&mut self, name: &str, span: Span, properties: &Properties<'a>) {
        let small = |key| {
            properties.get(key).and_then(|property| {
                if let Expr::Length(value, unit) = self.static_value(*property) {
                    if unit == "px" && *value < MINIMUM_TARGET_PX {
                        return Some(*value);
                    }
                }
                None
            })
        };
        let difference = match (small("width"), small("height")) {
            (None, None) => return,
            (Some(w), Some(h)) => format!("{w}px wide and {h}px high"),
            (Some(w), None) => format!("{w}px wide"),
            (None, Some(h)) => format!("{h}px high"),
        };
        self.finding(
            "W8004",
            span,
            format!("{name} hit target is {difference} (minimum {MINIMUM_TARGET_PX}px per side)"),
            None,
            Vec::new(),
        );
    }

    pub(super) fn raw_literal(&mut self, property: &str, value: &Expr, span: Span) {
        let prefix = match (property, value) {
            ("color" | "background", Expr::Color(_)) => "",
            ("spacing" | "padding", Expr::Length(..)) => "space.",
            ("radius", Expr::Length(..)) => "radius.",
            ("height" | "width", Expr::Length(..)) => "size.",
            ("motion_distance", Expr::Length(..))
            | (
                "transition" | "motion_spring" | "motion_keyframes" | "motion_stagger"
                | "motion_layout",
                Expr::Duration(..),
            ) => "motion.",
            _ => return,
        };
        let candidate = self
            .tokens
            .values()
            .filter_map(|token| {
                let name = token.path.join(".");
                (self.visible(token, span)
                    && name.starts_with(prefix)
                    && same_literal(value, &token.value)
                    && !self.shadowed(token, span, &name))
                .then_some((token.span.file != span.file, name))
            })
            .min();
        if let Some((_, name)) = candidate {
            self.finding(
                "W8003",
                span,
                format!("raw {property} value matches token.{name}"),
                Some(format!("use token.{name}")),
                Vec::new(),
            );
        }
    }

    fn visible(&self, token: &TokenDecl, use_site: Span) -> bool {
        token.span.file == use_site.file
            || (self.resolved.is_bundled_std(token.span.file)
                && self
                    .resolved
                    .exports(token.span.file)
                    .contains_key(&format!("token.{}", token.path.join("."))))
    }

    fn shadowed(&self, token: &TokenDecl, use_site: Span, name: &str) -> bool {
        token.span.file != use_site.file
            && self
                .tokens
                .values()
                .any(|local| local.span.file == use_site.file && local.path.join(".") == name)
    }

    pub(super) fn inherit(
        &self,
        colors: Colors<'a>,
        properties: &Properties<'a>,
        shorthand: Option<(Span, &[String])>,
    ) -> Colors<'a> {
        let mut colors = colors.overridden(properties);
        if let Some(font) = properties.get("font") {
            colors.font = self.token(*font);
        } else if let Some((span, path)) = shorthand {
            colors.font = self.named_token(span, &path.join("."));
        }
        colors
    }

    pub(super) fn contrast(&mut self, colors: Colors<'a>, span: Span) {
        let Some((foreground, background)) = colors.foreground.zip(colors.background) else {
            return;
        };
        let Some((ink, paper)) = self.token(foreground).zip(self.token(background)) else {
            return;
        };
        let variants: BTreeSet<_> = ink
            .variants
            .iter()
            .chain(&paper.variants)
            .chain(colors.font.into_iter().flat_map(|font| &font.variants))
            .map(|variant| variant.name.as_str())
            .collect();
        for variant in std::iter::once(None).chain(variants.into_iter().map(Some)) {
            let min = if colors
                .font
                .is_some_and(|font| large_text(token_value(font, variant).0))
            {
                3.0
            } else {
                4.5
            };
            let (Some((ink_value, ink_span)), Some((paper_value, paper_span))) =
                (color(ink, variant), color(paper, variant))
            else {
                continue;
            };
            let ratio = contrast_ratio(ink_value, paper_value);
            if ratio >= min {
                continue;
            }
            // Keep the displayed ratio below the threshold for near misses.
            let ratio = if (ratio * 100.0).round() / 100.0 >= min {
                (ratio * 100.0).floor() / 100.0
            } else {
                ratio
            };
            let ratio = format!("{ratio:.2}");
            let ratio = ratio.trim_end_matches('0').trim_end_matches('.');
            let variant = variant.map_or_else(String::new, |name| format!(" ({name})"));
            let primary = if !self.resolved.is_bundled_std(ink_span.file) {
                ink_span
            } else if !self.resolved.is_bundled_std(paper_span.file) {
                paper_span
            } else {
                span
            };
            self.finding(
                "W8001",
                primary,
                format!(
                    "contrast {ratio}:1 < {min}:1 for token.{} on token.{}{variant}",
                    ink.path.join("."),
                    paper.path.join(".")
                ),
                None,
                if primary == paper_span {
                    vec![ink_span]
                } else {
                    vec![paper_span]
                },
            );
        }
    }
}

fn same_literal(left: &Expr, right: &Expr) -> bool {
    match (left, right) {
        (Expr::Length(..) | Expr::Duration(..) | Expr::Color(_), _) => left == right,
        _ => false,
    }
}

fn token_value<'a>(token: &'a TokenDecl, theme: Option<&str>) -> (&'a Expr, Span) {
    token
        .variants
        .iter()
        .find(|variant| Some(variant.name.as_str()) == theme)
        .map_or((&token.value, token.span), |variant| {
            (&variant.value, variant.span)
        })
}

fn color(token: &TokenDecl, theme: Option<&str>) -> Option<(u32, Span)> {
    let (value, span) = token_value(token, theme);
    match value {
        Expr::Color(value) => Some((*value, span)),
        _ => None,
    }
}

fn large_text(value: &Expr) -> bool {
    let Expr::Record(fields) = value else {
        return false;
    };
    let size = fields
        .iter()
        .find_map(|(name, value)| match (name.as_str(), value) {
            ("size", Expr::Length(value, unit)) if unit == "px" => Some(*value),
            _ => None,
        })
        .unwrap_or_default();
    let bold = fields.iter().any(|(name, value)| {
        name == "weight" && matches!(value, Expr::Int(weight) if *weight >= 700)
    });
    size >= 24.0 || (size >= 56.0 / 3.0 && bold)
}

/// WCAG 2.x contrast ratio using sRGB transfer and relative luminance.
#[must_use]
pub fn contrast_ratio(ink: u32, paper: u32) -> f64 {
    let luminance = |value: u32| {
        let linear = |shift| {
            let srgb = f64::from((value >> shift) & 0xFFu32) / 255.0;
            if srgb <= 0.04045 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
    };
    let (ink, paper) = (luminance(ink), luminance(paper));
    (ink.max(paper) + 0.05) / (ink.min(paper) + 0.05)
}
