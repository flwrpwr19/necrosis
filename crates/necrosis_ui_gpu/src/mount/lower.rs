use std::{collections::HashMap, num::NonZeroU32};

use necrosis_check::Analysis;
use necrosis_diags::Span;
use necrosis_layout::{Align, LayoutMode, LayoutStyle, NodeId};
use necrosis_react::{PulseId, RegionKind, SurfacePlan};
use necrosis_resolve::Target;
use necrosis_syntax::{ElementExpr, Expr, SurfaceBody, SurfaceItem, TomeItem};

use crate::{Widget, WidgetTree};

use super::{
    value::{Callback, TextBinding, ValueExpr},
    Binding, Failure,
};

pub(super) struct Lowering<'a> {
    checked: &'a Analysis,
    plan: &'a SurfacePlan,
    paths: &'a HashMap<String, PulseId>,
    pub bindings: Vec<Option<Binding>>,
    pub callbacks: HashMap<NodeId, Callback>,
}

impl<'a> Lowering<'a> {
    pub fn new(
        checked: &'a Analysis,
        plan: &'a SurfacePlan,
        paths: &'a HashMap<String, PulseId>,
    ) -> Self {
        Self {
            checked,
            plan,
            paths,
            bindings: (0..plan.regions().len()).map(|_| None).collect(),
            callbacks: HashMap::new(),
        }
    }

    pub fn style_body(&self, body: &SurfaceBody, style: &mut LayoutStyle) -> Result<(), Failure> {
        for item in &body.items {
            if let SurfaceItem::Property(property) = &item.node {
                let [name] = property.path.as_slice() else {
                    return Err("unsupported native property path".into());
                };
                self.property(style, name, &property.value, item.span)?;
            }
        }
        Ok(())
    }

    pub fn body(
        &mut self,
        tree: &mut WidgetTree,
        parent: NodeId,
        body: &SurfaceBody,
    ) -> Result<(), Failure> {
        for item in &body.items {
            match &item.node {
                SurfaceItem::Element(element) => self.element(tree, parent, element, item.span)?,
                SurfaceItem::Property(_) => {}
                _ => {
                    return Err(
                        format!("unsupported native surface item at {:?}", item.span).into(),
                    )
                }
            }
        }
        Ok(())
    }

    fn element(
        &mut self,
        tree: &mut WidgetTree,
        parent: NodeId,
        elt: &ElementExpr,
        span: Span,
    ) -> Result<(), Failure> {
        let index = self
            .plan
            .regions()
            .iter()
            .position(|region| region.span == span && region.kind == RegionKind::Element)
            .ok_or("native element is missing its dependency region")?;
        if self.plan.regions()[index].child_surface.is_some() {
            return Err(format!("native child surface {} is unsupported", elt.name).into());
        }
        let (layout, widget, primary) = kind(&elt.name)?;
        let mut style = LayoutStyle {
            mode: layout,
            ..LayoutStyle::default()
        };
        let mut text = None;
        let mut disabled = None;
        let mut callback = None;
        for arg in &elt.args {
            let (name, expr) = match arg {
                Expr::NamedArgument(name, value) => (name.as_str(), value.as_ref()),
                value => (
                    primary.ok_or("unexpected positional widget argument")?,
                    value,
                ),
            };
            match (elt.name.as_str(), name) {
                ("Text", "text") | ("Button", "label") | ("Input", "value") => {
                    text = Some(TextBinding::compile(expr, self.paths, elt.name == "Text")?);
                }
                ("Input", "label") if matches!(expr, Expr::Str(_)) => {}
                ("Input" | "Button", "disabled") => {
                    disabled = Some(ValueExpr::compile(expr, self.paths, None)?);
                }
                ("Button", "on_press") | ("Input", "on_change") => {
                    callback = Some(Callback::compile(expr, self.paths, elt.name == "Input")?);
                }
                _ => self.property(&mut style, name, expr, span)?,
            }
        }
        if let Some(body) = &elt.body {
            self.style_body(body, &mut style)?;
        }
        let node = tree
            .append(parent, style, widget)
            .ok_or("widget cannot contain children")?;
        if elt.style.is_some() {
            let token = self
                .checked
                .inferred
                .element_style(elt.span)
                .ok_or("unresolved native text style")?;
            tree.typography.insert(node, token.clone());
        }
        if text.is_some() || disabled.is_some() {
            self.bindings[index] = Some(Binding {
                node,
                text,
                disabled,
                input: elt.name == "Input",
            });
        }
        if let Some(callback) = callback {
            self.callbacks.insert(node, callback);
        }
        if let Some(body) = &elt.body {
            self.body(tree, node, body)?;
        }
        Ok(())
    }

    fn property(
        &self,
        style: &mut LayoutStyle,
        name: &str,
        expr: &Expr,
        span: Span,
    ) -> Result<(), Failure> {
        let value = self.token(expr, span)?;
        match (name, value) {
            ("width" | "height" | "padding" | "spacing", Expr::Length(value, unit))
                if unit == "px" =>
            {
                let pixels = pixels(*value)?;
                match name {
                    "width" => style.width = Some(pixels),
                    "height" => style.height = Some(pixels),
                    "padding" => style.padding = pixels,
                    _ => style.gap = pixels,
                }
            }
            ("align", Expr::Str(value)) => {
                style.align = match value.as_str() {
                    "start" => Align::Start,
                    "end" => Align::End,
                    "center" => Align::Center,
                    "baseline" => Align::Baseline,
                    "stretch" => Align::Stretch,
                    _ => return Err(format!("unsupported native alignment {value}").into()),
                };
            }
            ("columns" | "rows", Expr::Int(count)) => {
                let count = u32::try_from(*count)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or("grid track count must be positive")?;
                let LayoutMode::Grid { columns, rows } = &mut style.mode else {
                    return Err("grid track property outside Grid".into());
                };
                if name == "columns" {
                    *columns = Some(count);
                } else {
                    *rows = Some(count);
                }
            }
            _ => {
                return Err(format!("unsupported native widget property {name} at {span:?}").into())
            }
        }
        Ok(())
    }

    fn token<'b>(&'b self, expr: &'b Expr, span: Span) -> Result<&'b Expr, Failure> {
        let Some(name) = expr.design_token_name() else {
            return Ok(expr);
        };
        let key = format!("token.{name}");
        let resolved = &self.checked.resolved;
        let declaration = resolved
            .references
            .iter()
            .find_map(|reference| match reference.target {
                Target::Symbol(id)
                    if reference.span == span && reference.path == [key.as_str()] =>
                {
                    Some(resolved.definitions[id.0].span)
                }
                _ => None,
            })
            .ok_or_else(|| format!("unresolved native token {name}"))?;
        for item in resolved
            .tomes
            .iter()
            .filter(|(file, _)| *file == declaration.file)
            .flat_map(|(_, parsed)| &parsed.tome.items)
        {
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            if let TomeItem::Token(token) = node {
                if item.span == declaration || token.span == declaration {
                    return Ok(&token.value);
                }
            }
        }
        Err(format!("missing native token declaration {name}").into())
    }
}

fn kind(name: &str) -> Result<(LayoutMode, Widget, Option<&'static str>), Failure> {
    let mode = match name {
        "Text" => return Ok((LayoutMode::Leaf, Widget::Text(String::new()), Some("text"))),
        "Button" => return Ok((LayoutMode::Leaf, Widget::button(""), Some("label"))),
        "Input" => return Ok((LayoutMode::Leaf, Widget::input(""), None)),
        "Column" => LayoutMode::Column,
        "Row" => LayoutMode::Row,
        "Grid" => LayoutMode::Grid {
            columns: None,
            rows: None,
        },
        "Scroll" => LayoutMode::Scroll,
        "Overlay" => LayoutMode::Overlay,
        "Spacer" => LayoutMode::Spacer,
        _ => return Err(format!("unsupported native widget {name}").into()),
    };
    Ok((mode, Widget::Container, None))
}

#[allow(clippy::cast_possible_truncation)]
fn pixels(value: f64) -> Result<f32, Failure> {
    let pixels = value as f32;
    if pixels.is_finite() && pixels >= 0.0 {
        Ok(pixels)
    } else {
        Err("invalid native length".into())
    }
}
