use std::sync::Arc;
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    num::NonZeroU32,
    time::Duration,
};

use necrosis_check::Analysis;
use necrosis_diags::Span;
use necrosis_infer::{PulseDependency, PulseProjection};
use necrosis_layout::{Align, LayoutMode, LayoutStyle, NodeId};
use necrosis_motion::Reveal;
use necrosis_react::{InstanceId, MotionProperty, RegionKind, Runtime, SurfacePlan};
use necrosis_resolve::Target;
use necrosis_syntax::{ElementExpr, Expr, Param, SurfaceBody, SurfaceItem, TomeItem, Type};

use crate::{widgets::Appearance, Widget, WidgetTree};

use super::{
    runtime_error, surface_at,
    value::{field_path, Callback, Constants, Environment, Paths, TextBinding, ValueExpr},
    Binding, EffectBinding, Failure, RegionKey,
};

pub(super) struct Scope<'p, 'scope> {
    pub plan: &'p SurfacePlan,
    pub instance: InstanceId,
    pub env: Environment<'scope>,
    pub handlers: &'scope Handlers,
}

pub(super) type Handlers = HashMap<String, Arc<Callback>>;
type SpanKey = (u32, u32, u32);
type RegionIndex = HashMap<(SpanKey, RegionKind), usize>;

fn span_key(span: Span) -> SpanKey {
    (span.file.0, span.start, span.end)
}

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
    regions_by_plan: HashMap<SpanKey, RegionIndex>,
    pub bindings: BTreeMap<RegionKey, Binding>,
    pub callbacks: HashMap<NodeId, Arc<Callback>>,
    pub effects: BTreeMap<RegionKey, Vec<EffectBinding>>,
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
            regions_by_plan: HashMap::new(),
            bindings: BTreeMap::new(),
            callbacks: HashMap::new(),
            effects: BTreeMap::new(),
        }
    }

    fn native_region(&mut self, plan: &SurfacePlan, span: Span, kind: RegionKind) -> Option<usize> {
        let regions = self
            .regions_by_plan
            .entry(span_key(plan.declaration))
            .or_insert_with(|| {
                let mut regions = RegionIndex::new();
                for (index, region) in plan.regions().iter().enumerate() {
                    if matches!(region.kind, RegionKind::Element | RegionKind::When) {
                        let key = (span_key(region.span), region.kind);
                        regions.entry(key).or_insert(index);
                    }
                }
                regions
            });
        regions.get(&(span_key(span), kind)).copied()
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
        let mut derived = Cow::Borrowed(scope.env.derived);
        for item in &body.items {
            let scope = Scope {
                plan: scope.plan,
                instance: scope.instance,
                env: Environment {
                    derived: &derived,
                    ..scope.env
                },
                handlers: scope.handlers,
            };
            match &item.node {
                SurfaceItem::Element(element) => {
                    self.element(tree, parent, element, item.span, &scope)?;
                }
                SurfaceItem::Property(_) => {}
                SurfaceItem::Derived(binding) => {
                    let value = ValueExpr::compile(&binding.value, scope.env, None)?;
                    derived
                        .to_mut()
                        .insert(binding.name.clone(), Arc::new(value));
                }
                SurfaceItem::When(when) => {
                    if when
                        .body
                        .items
                        .iter()
                        .any(|item| matches!(item.node, SurfaceItem::Property(_)))
                    {
                        return Err(
                            "native conditional widget branches cannot override parent properties"
                                .into(),
                        );
                    }
                    let node = tree
                        .append(
                            parent,
                            LayoutStyle {
                                mode: LayoutMode::Column,
                                ..LayoutStyle::default()
                            },
                            Widget::Container,
                        )
                        .ok_or("invalid conditional parent")?;
                    let region = self
                        .native_region(scope.plan, item.span, RegionKind::When)
                        .ok_or("native condition is missing its dependency region")?;
                    let predicate = ValueExpr::compile(&when.condition, scope.env, None)?;
                    self.effects
                        .entry((scope.instance, region))
                        .or_default()
                        .push(EffectBinding::Visible(node, predicate));
                    self.body(tree, node, &when.body, &scope)?;
                }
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
        let index = self
            .native_region(scope.plan, span, RegionKind::Element)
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
        self.motion(tree, node, scope, Some(index))?;
        if elt.style.is_some() {
            let token = self
                .checked
                .inferred
                .element_style(elt.span)
                .ok_or("unresolved native text style")?;
            tree.typography.insert(node, token.clone());
        }
        self.appearance(tree, node, elt.body.as_ref(), &elt.args, scope, span)?;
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
        let child_scope = Scope {
            plan,
            instance,
            env: Environment {
                paths: &paths,
                constants: &constants,
                derived: &HashMap::new(),
            },
            handlers: &handlers,
        };
        self.motion(tree, node, &child_scope, None)?;
        self.appearance(
            tree,
            node,
            Some(&source.body),
            &[],
            &child_scope,
            source.span,
        )?;
        let result = self.body(tree, node, &source.body, &child_scope);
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

    pub fn appearance(
        &self,
        tree: &mut WidgetTree,
        node: NodeId,
        body: Option<&SurfaceBody>,
        args: &[Expr],
        scope: &Scope<'a, '_>,
        span: Span,
    ) -> Result<(), Failure> {
        let named = args.iter().filter_map(|expr| match expr {
            Expr::NamedArgument(name, expr) => Some((name.as_str(), expr.as_ref(), span)),
            _ => None,
        });
        let properties =
            body.into_iter()
                .flat_map(|body| &body.items)
                .filter_map(|item| match &item.node {
                    SurfaceItem::Property(property) => {
                        let [name] = property.path.as_slice() else {
                            return None;
                        };
                        Some((name.as_str(), &property.value, item.span))
                    }
                    _ => None,
                });
        let mut appearance = Appearance::default();
        let mut customized = false;
        for (name, expr, span) in named
            .chain(properties)
            .filter(|(name, _, _)| is_appearance(name))
        {
            let value = self.token(expr, span)?;
            match (name, value) {
                ("color" | "background", Expr::Color(rgb)) => {
                    let [_, r, g, b] = rgb.to_be_bytes();
                    if name == "color" {
                        appearance.color = Some([r, g, b, 255]);
                    } else {
                        appearance.background = Some([r, g, b, 255]);
                    }
                }
                ("radius", Expr::Length(value, unit)) if unit == "px" => {
                    appearance.radius = Some(pixels(*value)?);
                }
                ("font", Expr::Record(fields)) => {
                    tree.typography.insert(
                        node,
                        necrosis_infer::TextStyle {
                            base: fields.iter().cloned().collect(),
                            appearances: BTreeMap::new(),
                        },
                    );
                }
                ("placeholder", value) => {
                    let Some(super::PulseValue::Text(text)) = scope.env.constant(value) else {
                        return Err("native placeholder expects a string constant".into());
                    };
                    appearance.placeholder = Some(text);
                }
                _ => return Err(format!("unsupported native appearance property {name}").into()),
            }
            customized = true;
        }
        if customized {
            tree.appearance.insert(node, appearance);
        }
        Ok(())
    }

    pub fn motion(
        &mut self,
        tree: &mut WidgetTree,
        node: NodeId,
        scope: &Scope<'a, '_>,
        owner: Option<usize>,
    ) -> Result<(), Failure> {
        let mut properties = BTreeMap::new();
        for binding in scope.plan.motion().filter(|binding| binding.owner == owner) {
            properties.insert(binding.property, binding);
        }
        for (kind, binding) in properties {
            if kind == MotionProperty::Target {
                let expr = ValueExpr::compile(&binding.value, scope.env, None)?;
                self.effects
                    .entry((scope.instance, binding.region))
                    .or_default()
                    .push(EffectBinding::Target(node, expr));
                continue;
            }
            let value = self.token(&binding.value, binding.span)?;
            let actor = tree.motion.nodes.entry(node).or_default();
            match (kind, value) {
                (MotionProperty::Spring, value) => actor.spring = duration(value)?,
                (MotionProperty::Keyframes, value) => {
                    let duration = duration(value)?;
                    actor.reveal = Some((duration, Reveal::new(duration)?));
                }
                (MotionProperty::Stagger, value) => actor.stagger = duration(value)?,
                (MotionProperty::Layout, value) => actor.layout = duration(value)?,
                (MotionProperty::Sequence, Expr::Bool(value)) => actor.sequence = *value,
                (MotionProperty::Distance, Expr::Length(value, unit)) if unit == "px" => {
                    actor.distance = finite(*value)?;
                }
                (MotionProperty::Frequency, Expr::Float(value)) if (0.1..=30.0).contains(value) => {
                    actor.frequency = finite(*value)?;
                }
                (MotionProperty::Damping, Expr::Float(value)) if (0.0..=10.0).contains(value) => {
                    actor.damping = finite(*value)?;
                }
                _ => return Err(format!("unsupported native motion property {kind:?}").into()),
            }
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
        if is_appearance(name) || MotionProperty::from_name(name).is_some() {
            return Ok(());
        }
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

fn is_appearance(name: &str) -> bool {
    matches!(
        name,
        "color" | "background" | "radius" | "font" | "placeholder"
    )
}

fn duration(value: &Expr) -> Result<Duration, Failure> {
    let Expr::Duration(value, unit) = value else {
        return Err("expected a motion duration".into());
    };
    let seconds = match unit.as_str() {
        "ms" => value / 1_000.0,
        "s" => *value,
        _ => return Err("unsupported motion duration unit".into()),
    };
    Ok(Duration::try_from_secs_f64(seconds)?)
}

#[allow(clippy::cast_possible_truncation)]
fn finite(value: f64) -> Result<f32, Failure> {
    let value = value as f32;
    if value.is_finite() {
        Ok(value)
    } else {
        Err("native motion value is out of range".into())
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
