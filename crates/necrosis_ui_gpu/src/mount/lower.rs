use std::sync::Arc;
use std::{
    collections::{BTreeMap, HashMap},
    num::NonZeroU32,
};

use necrosis_check::Analysis;
use necrosis_diags::Span;
use necrosis_infer::{PulseDependency, PulseProjection};
use necrosis_layout::{Align, LayoutMode, LayoutStyle, NodeId};
use necrosis_react::{InstanceId, RegionKind, Runtime, SurfacePlan};
use necrosis_resolve::Target;
use necrosis_syntax::{ElementExpr, Expr, Param, SurfaceBody, SurfaceItem, TomeItem, Type};

use crate::{Widget, WidgetTree};

use super::{
    runtime_error, surface_at,
    value::{field_path, Callback, Constants, Environment, Paths, TextBinding, ValueExpr},
    Binding, Failure, RegionKey,
};

pub(super) struct Scope<'p, 'scope> {
    pub plan: &'p SurfacePlan,
    pub instance: InstanceId,
    pub env: Environment<'scope>,
    pub handlers: &'scope Handlers,
}

pub(super) type Handlers = HashMap<String, Arc<Callback>>;

impl Scope<'_, '_> {
    fn callback(&self, expr: &Expr, input: bool) -> Result<Arc<Callback>, Failure> {
        if let Expr::Ident(name) = expr {
            self.handlers
                .get(name)
                .cloned()
                .ok_or_else(|| format!("unbound native callback {name}").into())
        } else {
            Ok(Arc::new(Callback::compile(expr, self.env, input)?))
        }
    }
}

pub(super) struct Lowering<'a> {
    checked: &'a Analysis,
    plans: &'a [Arc<SurfacePlan>],
    pub runtime: Runtime<'static>,
    active: Vec<Span>,
    pub bindings: BTreeMap<RegionKey, Binding>,
    pub callbacks: HashMap<NodeId, Arc<Callback>>,
}

impl<'a> Lowering<'a> {
    pub fn new(
        checked: &'a Analysis,
        plans: &'a [Arc<SurfacePlan>],
        runtime: Runtime<'static>,
    ) -> Self {
        Self {
            checked,
            plans,
            runtime,
            active: Vec::new(),
            bindings: BTreeMap::new(),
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
        scope: &Scope<'a, '_>,
    ) -> Result<(), Failure> {
        for item in &body.items {
            match &item.node {
                SurfaceItem::Element(element) => {
                    self.element(tree, parent, element, item.span, scope)?;
                }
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
        scope: &Scope<'a, '_>,
    ) -> Result<(), Failure> {
        let index = scope
            .plan
            .regions()
            .iter()
            .position(|region| region.span == span && region.kind == RegionKind::Element)
            .ok_or("native element is missing its dependency region")?;
        if let Some(declaration) = scope.plan.regions()[index].child_surface {
            return self.child(tree, parent, elt, scope, index, declaration);
        }
        let (layout, widget, primary) = kind(&elt.name)?;
        let mut style = LayoutStyle {
            mode: layout,
            ..LayoutStyle::default()
        };
        let mut text = None;
        let mut accessible_label = None;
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
                    text = Some(TextBinding::compile(expr, scope.env, elt.name == "Text")?);
                }
                ("Input", "label") => {
                    accessible_label = Some(TextBinding::compile(expr, scope.env, false)?);
                }
                ("Input" | "Button", "disabled") => {
                    disabled = Some(ValueExpr::compile(expr, scope.env, None)?);
                }
                ("Button", "on_press") | ("Input", "on_change") => {
                    callback = Some(scope.callback(expr, elt.name == "Input")?);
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
        if text.is_some() || disabled.is_some() || accessible_label.is_some() {
            self.bindings.insert(
                (scope.instance, index),
                Binding {
                    node,
                    text,
                    disabled,
                    accessible_label,
                    input: elt.name == "Input",
                },
            );
        }
        if let Some(callback) = callback {
            self.callbacks.insert(node, callback);
        }
        if let Some(body) = &elt.body {
            self.body(tree, node, body, scope)?;
        }
        Ok(())
    }

    fn child(
        &mut self,
        tree: &mut WidgetTree,
        parent: NodeId,
        element: &ElementExpr,
        scope: &Scope<'a, '_>,
        region: usize,
        declaration: Span,
    ) -> Result<(), Failure> {
        if declaration == scope.plan.declaration || self.active.contains(&declaration) {
            return Err(format!("recursive native surface constructor {}", element.name).into());
        }
        if element.body.is_some() || element.style.is_some() {
            return Err(
                "native child constructors take arguments without a body or style shorthand".into(),
            );
        }
        let plan = self
            .plans
            .iter()
            .find(|plan| plan.declaration == declaration)
            .ok_or("child plan missing")?;
        let source = surface_at(self.checked, declaration).ok_or("child declaration missing")?;
        let arguments = child_arguments(&source.params, &element.args)?;
        let mut layout = LayoutStyle {
            mode: LayoutMode::Column,
            ..LayoutStyle::default()
        };
        self.style_body(&source.body, &mut layout)?;
        let node = tree
            .append(parent, layout, Widget::Container)
            .ok_or("invalid child parent")?;
        let instance = self
            .runtime
            .mount_child_shared(Arc::clone(plan), scope.instance, region)
            .map_err(runtime_error)?;
        let mut paths = HashMap::new();
        let mut constants = Constants::new();
        let mut handlers = Handlers::new();
        for (param, expr) in source.params.iter().zip(arguments) {
            if let Type::Fn { params, .. } = &param.ty {
                if params.len() > 1 {
                    return Err("native child callbacks support at most one argument".into());
                }
                handlers.insert(param.name.clone(), scope.callback(expr, params.len() == 1)?);
                continue;
            }
            if let Some(value) = scope.env.constant(expr) {
                constants.insert(param.name.clone(), value);
                continue;
            }
            if matches!(&param.ty, Type::Named { path, args }
                if args.is_empty() && path.len() == 1
                    && matches!(path[0].as_str(), "int" | "str" | "bool"))
            {
                return Err(format!(
                    "native scalar argument {} requires a literal or a forwarded scalar constant",
                    param.name
                )
                .into());
            }
            self.forward_pulses(instance, param, expr, scope.env.paths, &mut paths)?;
        }
        self.active.push(scope.plan.declaration);
        let result = self.body(
            tree,
            node,
            &source.body,
            &Scope {
                plan,
                instance,
                env: Environment {
                    paths: &paths,
                    constants: &constants,
                },
                handlers: &handlers,
            },
        );
        self.active.pop();
        result
    }

    fn forward_pulses(
        &mut self,
        instance: InstanceId,
        param: &Param,
        expr: &Expr,
        source: &Paths,
        paths: &mut Paths,
    ) -> Result<(), Failure> {
        let prefix =
            field_path(expr).ok_or("native child arguments currently forward bound pulse paths")?;
        let mut found = false;
        for (path, &cell) in source {
            let Some(tail) = path.strip_prefix(&prefix) else {
                continue;
            };
            let projections = if tail.is_empty() {
                Vec::new()
            } else if let Some(fields) = tail.strip_prefix('.') {
                fields
                    .split('.')
                    .map(|field| PulseProjection::Field(field.into()))
                    .collect()
            } else {
                continue;
            };
            self.runtime
                .bind_pulse(
                    instance,
                    PulseDependency {
                        declaration: param.span,
                        projections,
                    },
                    cell,
                )
                .map_err(runtime_error)?;
            paths.insert(format!("{}{tail}", param.name), cell);
            found = true;
        }
        if !found {
            return Err(format!("unbound native child argument {prefix}").into());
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

fn child_arguments<'a>(params: &[Param], supplied: &'a [Expr]) -> Result<Vec<&'a Expr>, Failure> {
    let mut result = vec![None; params.len()];
    for argument in supplied {
        let (index, expr) = match argument {
            Expr::NamedArgument(name, value) => (
                params.iter().position(|param| param.name == *name),
                value.as_ref(),
            ),
            expr => (result.iter().position(Option::is_none), expr),
        };
        let index = index.ok_or("unknown or excess native child argument")?;
        if result[index].replace(expr).is_some() {
            return Err("duplicate native child argument".into());
        }
    }
    result
        .into_iter()
        .collect::<Option<_>>()
        .ok_or_else(|| "missing native child argument".into())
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
