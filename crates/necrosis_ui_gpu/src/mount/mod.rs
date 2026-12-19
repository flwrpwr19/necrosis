use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    sync::Arc,
    time::{Duration, Instant},
};

use necrosis_check::Analysis;
use necrosis_diags::Span;
use necrosis_infer::{PulseDependency, PulseProjection};
use necrosis_layout::{LayoutMode, LayoutStyle, NodeId, Paint, Size};
use necrosis_react::{InstanceId, PulseId, Runtime, SurfacePlan};
use necrosis_resolve::Target;
use necrosis_syntax::{FieldDecl, SurfaceDecl, TissueDecl, TomeItem, Type};

use crate::{
    AccessibilityAction, AccessibilityTree, MotionPreference, TextStyle, TextSystem, WidgetAction,
    WidgetEvent, WidgetTree,
};

mod lower;
#[cfg(all(feature = "window", target_os = "macos"))]
mod macos_accessibility;
mod value;
#[cfg(feature = "window")]
mod window;

use lower::{Lowering, Scope};
use value::{Callback, Environment, Paths, TextBinding, ValueExpr, Values};

type Failure = Box<dyn Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PulseValue {
    Int(i64),
    Bool(bool),
    Text(String),
}

/// A checked surface ready to mount with caller-provided initial pulse values.
pub struct NativeProgram<'a> {
    checked: &'a Analysis,
    source: &'a SurfaceDecl,
    plans: Vec<Arc<SurfacePlan>>,
    entry: usize,
}

impl<'a> NativeProgram<'a> {
    /// Select a checked, uniquely named surface.
    ///
    /// # Errors
    ///
    /// Returns an error for a missing or ambiguous surface or invalid semantic inputs.
    pub fn lower(checked: &'a Analysis, name: &str) -> Result<Self, Failure> {
        let plans = necrosis_react::lower(&checked.resolved, &checked.inferred)
            .map_err(|_| "could not build the native surface dependency plan")?
            .into_iter()
            .map(Arc::new)
            .collect::<Vec<_>>();
        let mut matches = plans
            .iter()
            .enumerate()
            .filter(|(_, plan)| plan.name == name);
        let (entry, plan) = matches
            .next()
            .ok_or_else(|| format!("no surface named {name}"))?;
        if matches.next().is_some() {
            return Err(format!("surface name {name} is ambiguous").into());
        }
        let source = surface_at(checked, plan.declaration).ok_or("surface declaration missing")?;
        Ok(Self {
            checked,
            source,
            plans,
            entry,
        })
    }

    /// Build an independent retained tree and bind concrete parameter paths to pulses.
    ///
    /// # Errors
    ///
    /// Returns an error for unknown bindings or unsupported native constructs.
    pub fn mount<'input>(
        &self,
        initial: impl IntoIterator<Item = (&'input str, PulseValue)>,
    ) -> Result<NativeSurface, Failure> {
        let mut runtime = Runtime::default();
        let plan = &self.plans[self.entry];
        let instance = runtime
            .mount_shared(Arc::clone(plan), None)
            .map_err(runtime_error)?;
        let (paths, values) = self.mount_seeds(initial, &mut runtime, instance)?;
        let mut style = LayoutStyle {
            mode: LayoutMode::Column,
            ..LayoutStyle::default()
        };
        let mut lowering = Lowering::new(self.checked, &self.plans, runtime);
        let constants = HashMap::new();
        let handlers = HashMap::new();
        let scope = Scope {
            plan,
            instance,
            env: Environment {
                paths: &paths,
                constants: &constants,
                derived: &HashMap::new(),
            },
            handlers: &handlers,
        };
        lowering.style_body(&self.source.body, &mut style)?;
        let mut tree = WidgetTree::new(style);
        let root = tree.root();
        lowering.appearance(
            &mut tree,
            root,
            Some(&self.source.body),
            &[],
            &scope,
            self.source.span,
        )?;
        lowering.motion(&mut tree, root, &scope, None)?;
        lowering.body(&mut tree, root, &self.source.body, &scope)?;
        let Lowering {
            bindings,
            callbacks,
            effects,
            runtime,
            ..
        } = lowering;
        let mut controlled = BTreeMap::<_, Vec<_>>::new();
        for binding in bindings.values().filter(|binding| binding.input) {
            if let Some(TextBinding::Value(ValueExpr::Pulse(cell))) = &binding.text {
                controlled.entry(*cell).or_default().push(binding.node);
            }
        }
        Ok(NativeSurface {
            runtime,
            tree,
            values,
            paths,
            pending: bindings.keys().chain(effects.keys()).copied().collect(),
            bindings,
            effects,
            callbacks,
            controlled,
            frame_style: None,
            dirty: true,
            viewport: None,
            clock: Instant::now(),
            preference: MotionPreference::Full,
        })
    }
    /// Mount preview pulses with zero, false, and empty-string defaults.
    /// Explicit seeds override matching declarations. Replacement builds can
    /// ignore stale seeds after a field is removed or its type changes.
    ///
    /// # Errors
    ///
    /// Returns an error for an unsupported mount or a mismatched seed in strict mode.
    pub fn mount_preview<'input>(
        &self,
        seeds: impl IntoIterator<Item = (&'input str, PulseValue)>,
        strict: bool,
    ) -> Result<NativeSurface, Failure> {
        let mut initial = BTreeMap::new();
        for param in &self.source.params {
            self.collect_defaults(
                &param.name,
                &param.ty,
                param.span,
                &mut Vec::new(),
                &mut initial,
            );
        }
        let mut seen = BTreeSet::new();
        for (name, seed) in seeds {
            if !seen.insert(name) {
                return Err(format!("duplicate native pulse seed {name}").into());
            }
            match initial.get_mut(name) {
                Some(value) if same_kind(value, &seed) => *value = seed,
                _ if strict => {
                    return Err(format!("no native pulse of the supplied type at {name}").into())
                }
                _ => {}
            }
        }
        self.mount(
            initial
                .iter()
                .map(|(path, value)| (path.as_str(), value.clone())),
        )
    }

    fn mount_seeds<'input>(
        &self,
        initial: impl IntoIterator<Item = (&'input str, PulseValue)>,
        runtime: &mut Runtime<'_>,
        instance: InstanceId,
    ) -> Result<(Paths, Values), Failure> {
        let mut paths = HashMap::new();
        let mut values = BTreeMap::new();
        let mut fields_by_type = FieldIndex::new();
        for (path, value) in initial {
            let mut parts = path.split('.');
            let name = parts.next().unwrap_or_default();
            let param = self
                .source
                .params
                .iter()
                .find(|param| param.name == name)
                .ok_or_else(|| format!("unknown native pulse root {name}"))?;
            let parts: Vec<_> = parts.collect();
            if parts.iter().any(|part| part.is_empty()) || paths.contains_key(path) {
                return Err(format!("invalid or duplicate native pulse path {path}").into());
            }
            if !self.matches_pulse_type(&param.ty, param.span, &parts, &value, &mut fields_by_type)
            {
                return Err(format!("no native pulse of the supplied type at {path}").into());
            }
            let cell = runtime.create_pulse();
            runtime
                .bind_pulse(
                    instance,
                    PulseDependency {
                        declaration: param.span,
                        projections: parts
                            .into_iter()
                            .map(|part| PulseProjection::Field(part.into()))
                            .collect(),
                    },
                    cell,
                )
                .map_err(runtime_error)?;
            paths.insert(path.to_owned(), cell);
            values.insert(cell, value);
        }
        Ok((paths, values))
    }

    fn collect_defaults(
        &self,
        path: &str,
        ty: &Type,
        span: Span,
        active: &mut Vec<Span>,
        values: &mut BTreeMap<String, PulseValue>,
    ) {
        if let Some(value) = pulse_default(ty) {
            values.insert(path.into(), value);
        } else if let Some(tissue) = self.tissue(ty, span) {
            if active.contains(&tissue.span) {
                return;
            }
            active.push(tissue.span);
            for field in &tissue.fields {
                self.collect_defaults(
                    &format!("{path}.{}", field.name),
                    &field.ty,
                    field.span,
                    active,
                    values,
                );
            }
            active.pop();
        }
    }

    fn matches_pulse_type(
        &self,
        mut ty: &'a Type,
        mut span: Span,
        fields: &[&str],
        value: &PulseValue,
        fields_by_type: &mut FieldIndex<'a>,
    ) -> bool {
        for name in fields {
            let indexed = fields_by_type
                .entry((span.file.0, span.start, span.end))
                .or_insert_with(|| {
                    let mut fields = HashMap::new();
                    if let Some(tissue) = self.tissue(ty, span) {
                        for field in &tissue.fields {
                            fields.entry(field.name.as_str()).or_insert(field);
                        }
                    }
                    fields
                });
            let Some(field) = indexed.get(name) else {
                return false;
            };
            ty = &field.ty;
            span = field.span;
        }
        pulse_default(ty).is_some_and(|expected| same_kind(&expected, value))
    }

    fn tissue(&self, ty: &Type, span: Span) -> Option<&'a TissueDecl> {
        let Type::Named { path, args } = ty else {
            return None;
        };
        if !args.is_empty() {
            return None;
        }
        let resolved = &self.checked.resolved;
        let declaration =
            resolved
                .references
                .iter()
                .find_map(|reference| match reference.target {
                    Target::Symbol(id) if reference.span == span && reference.path == *path => {
                        Some(resolved.definitions[id.0].span)
                    }
                    _ => None,
                })?;
        resolved
            .tomes
            .iter()
            .filter(|(file, _)| *file == declaration.file)
            .flat_map(|(_, parsed)| &parsed.tome.items)
            .find_map(|item| {
                let mut node = &item.node;
                while let TomeItem::Expose(inner) = node {
                    node = &inner.node;
                }
                if let TomeItem::Tissue(tissue) = node {
                    if tissue.span == declaration || item.span == declaration {
                        return Some(tissue);
                    }
                }
                None
            })
    }
}

fn same_kind(left: &PulseValue, right: &PulseValue) -> bool {
    std::mem::discriminant(left) == std::mem::discriminant(right)
}

fn pulse_default(ty: &Type) -> Option<PulseValue> {
    let Type::Named { path, args } = ty else {
        return None;
    };
    let [Type::Named {
        path: payload,
        args: inner,
    }] = args.as_slice()
    else {
        return None;
    };
    if path.as_slice() != ["pulse"] || !inner.is_empty() {
        return None;
    }
    match payload.as_slice() {
        [kind] if kind == "int" => Some(PulseValue::Int(0)),
        [kind] if kind == "bool" => Some(PulseValue::Bool(false)),
        [kind] if kind == "str" => Some(PulseValue::Text(String::new())),
        _ => None,
    }
}

fn surface_at(checked: &Analysis, declaration: Span) -> Option<&SurfaceDecl> {
    checked
        .resolved
        .tomes
        .iter()
        .filter(|(file, _)| *file == declaration.file)
        .flat_map(|(_, parsed)| &parsed.tome.items)
        .find_map(|item| {
            if item.span != declaration {
                return None;
            }
            let mut node = &item.node;
            while let TomeItem::Expose(inner) = node {
                node = &inner.node;
            }
            if let TomeItem::Surface(surface) = node {
                Some(surface)
            } else {
                None
            }
        })
}

type RegionKey = (InstanceId, usize);
type FieldIndex<'a> = HashMap<(u32, u32, u32), HashMap<&'a str, &'a FieldDecl>>;

/// The paint list and amount of binding work performed for one display frame.
pub struct NativeFrame {
    pub paint: Vec<Paint>,
    pub refreshed_widgets: usize,
}

/// A mounted native surface. Pulse values and interaction focus belong to this instance.
pub struct NativeSurface {
    runtime: Runtime<'static>,
    tree: WidgetTree,
    values: BTreeMap<PulseId, PulseValue>,
    paths: HashMap<String, PulseId>,
    bindings: BTreeMap<RegionKey, Binding>,
    effects: BTreeMap<RegionKey, Vec<EffectBinding>>,
    callbacks: HashMap<NodeId, Arc<Callback>>,
    pending: BTreeSet<RegionKey>,
    controlled: BTreeMap<PulseId, Vec<NodeId>>,
    frame_style: Option<(String, f32, f32, [u8; 4])>,
    dirty: bool,
    viewport: Option<Size>,
    clock: Instant,
    preference: MotionPreference,
}

enum EffectBinding {
    Visible(NodeId, ValueExpr),
    Target(NodeId, ValueExpr),
}

struct Binding {
    node: NodeId,
    text: Option<TextBinding>,
    disabled: Option<ValueExpr>,
    accessible_label: Option<TextBinding>,
    input: bool,
}

impl NativeSurface {
    #[must_use]
    pub fn pulse(&self, path: &str) -> Option<&PulseValue> {
        self.values.get(self.paths.get(path)?)
    }

    /// Copy live values by concrete path and payload type into a replacement.
    /// Returns the paths whose old payload type no longer matches.
    ///
    /// # Errors
    ///
    /// Returns an error if an otherwise compatible binding cannot be updated.
    pub fn restore_pulses_from(&mut self, previous: &Self) -> Result<Vec<String>, Failure> {
        let mut changed = Vec::new();
        let mut writes = BTreeMap::new();
        for (path, &cell) in &self.paths {
            if let Some(old) = previous.pulse(path) {
                if same_kind(old, &self.values[&cell]) {
                    writes.insert(cell, old.clone());
                } else {
                    changed.push(path.clone());
                }
            }
        }
        self.commit(writes)?;
        changed.sort_unstable();
        Ok(changed)
    }

    /// Set a bound pulse and enqueue its readers for the next render.
    ///
    /// # Errors
    ///
    /// Returns an error for missing paths, mismatched payload types, or invalid runtime bindings.
    pub fn set_pulse(&mut self, path: &str, value: PulseValue) -> Result<(), Failure> {
        let id = *self
            .paths
            .get(path)
            .ok_or_else(|| format!("unbound pulse {path}"))?;
        self.validate_write(id, &value)?;
        self.apply_write(id, value)
    }

    /// Dispatch input and commit any source callback writes as one transaction.
    ///
    /// # Errors
    ///
    /// Returns an error if the callback fails, leaving its pulse values untouched.
    pub fn dispatch(&mut self, event: WidgetEvent<'_>) -> Result<(), Failure> {
        let action = self.tree.handle(event);
        self.dispatch_action(action)
    }

    /// Snapshot the checked surface's current accessibility roles and values.
    #[must_use]
    pub fn accessibility(&self) -> AccessibilityTree {
        self.tree.accessibility()
    }

    /// Handle an assistive action with the same transaction as other input.
    ///
    /// # Errors
    ///
    /// Returns an error if the source callback fails.
    pub fn dispatch_accessibility(
        &mut self,
        node: NodeId,
        request: AccessibilityAction<'_>,
    ) -> Result<(), Failure> {
        let action = self.tree.accessibility_action(node, request);
        self.dispatch_action(action)
    }

    fn dispatch_action(&mut self, action: Option<WidgetAction>) -> Result<(), Failure> {
        self.dirty = true;
        let (node, input) = match action {
            Some(WidgetAction::Activate(node)) => (node, None),
            Some(WidgetAction::Edit { node, value }) => (node, Some(PulseValue::Text(value))),
            None => return Ok(()),
        };
        if let Some(callback) = self.callbacks.get(&node) {
            let writes = callback.evaluate(&self.values, input.as_ref())?;
            self.commit(writes)?;
        }
        Ok(())
    }

    fn commit(&mut self, writes: BTreeMap<PulseId, PulseValue>) -> Result<(), Failure> {
        for (id, value) in &writes {
            self.validate_write(*id, value)?;
        }
        for (id, value) in writes {
            self.apply_write(id, value)?;
        }
        Ok(())
    }

    fn validate_write(&self, id: PulseId, value: &PulseValue) -> Result<(), Failure> {
        let previous = self.values.get(&id).ok_or("unbound pulse in callback")?;
        if !same_kind(previous, value) {
            return Err("pulse payload type mismatch".into());
        }
        Ok(())
    }

    fn apply_write(&mut self, id: PulseId, value: PulseValue) -> Result<(), Failure> {
        if self.values[&id] != value {
            self.runtime.queue_pulse(id).map_err(runtime_error)?;
            // Keep an accepted input edit available to the next input event.
            if let (PulseValue::Text(text), Some(nodes)) = (&value, self.controlled.get(&id)) {
                for &node in nodes {
                    let _ = self.tree.set_input(node, text);
                }
            }
            self.values.insert(id, value);
        }
        Ok(())
    }

    /// Refresh dirty widget bindings and produce at most one layout and paint.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid expressions, geometry, or font data.
    pub fn render(
        &mut self,
        viewport: Size,
        fonts: &mut TextSystem,
        style: TextStyle<'_>,
    ) -> Result<Option<NativeFrame>, Failure> {
        self.render_at(viewport, fonts, style, self.clock.elapsed())
    }

    /// Set the animation preference for the next frame.
    pub fn set_motion_preference(&mut self, preference: MotionPreference) {
        if self.preference != preference {
            self.preference = preference;
            self.dirty = true;
        }
    }

    #[must_use]
    pub fn motion_active(&self) -> bool {
        self.tree.motion.active
    }

    /// Refresh a frame at a supplied elapsed time for deterministic sampling.
    ///
    /// # Errors
    ///
    /// Returns errors from widget bindings, layout, or text shaping.
    pub fn render_at(
        &mut self,
        viewport: Size,
        fonts: &mut TextSystem,
        style: TextStyle<'_>,
        elapsed: Duration,
    ) -> Result<Option<NativeFrame>, Failure> {
        self.tree.motion.time(elapsed, self.preference);
        let batch = self.runtime.flush();
        for (instance, update) in batch.instances() {
            for region in update.regions() {
                let key = (instance, region);
                if self.bindings.contains_key(&key) || self.effects.contains_key(&key) {
                    self.pending.insert(key);
                }
            }
        }
        let mut refreshed_widgets = 0;
        while let Some(key) = self.pending.first().copied() {
            if let Some(binding) = self.bindings.get(&key) {
                binding.apply(&mut self.tree, &self.values)?;
                refreshed_widgets += 1;
            }
            if let Some(effects) = self.effects.get(&key) {
                for effect in effects {
                    effect.apply(&mut self.tree, &self.values)?;
                }
            }
            self.dirty = true;
            self.pending.remove(&key);
        }
        let style_key = (
            style.family,
            style.font_size,
            style.line_height,
            style.color,
        );
        let previous_style = self
            .frame_style
            .as_ref()
            .map(|(family, size, height, color)| (family.as_str(), *size, *height, *color));
        if !self.dirty
            && !self.motion_active()
            && self.viewport == Some(viewport)
            && previous_style == Some(style_key)
        {
            return Ok(None);
        }
        let paint = self.tree.frame(viewport, fonts, style)?;
        self.dirty = false;
        self.viewport = Some(viewport);
        self.frame_style = Some((
            style.family.into(),
            style.font_size,
            style.line_height,
            style.color,
        ));
        Ok(Some(NativeFrame {
            paint,
            refreshed_widgets,
        }))
    }
}

impl EffectBinding {
    fn apply(
        &self,
        tree: &mut WidgetTree,
        values: &BTreeMap<PulseId, PulseValue>,
    ) -> Result<(), Failure> {
        let (Self::Visible(node, expr) | Self::Target(node, expr)) = self;
        let PulseValue::Bool(value) = expr.evaluate(values, &BTreeMap::new(), None)? else {
            return Err("native condition or motion target expects bool".into());
        };
        match self {
            Self::Visible(..) => tree.set_hidden(*node, !value),
            Self::Target(..) => tree.motion.target(*node, value)?,
        }
        Ok(())
    }
}

impl Binding {
    fn apply(
        &self,
        tree: &mut WidgetTree,
        values: &BTreeMap<PulseId, PulseValue>,
    ) -> Result<(), Failure> {
        if let Some(text) = &self.text {
            let value = text.evaluate(values)?;
            let _ = if self.input {
                tree.set_input(self.node, value)
            } else {
                tree.set_label(self.node, value)
            };
        }
        if let Some(label) = &self.accessible_label {
            let _ = tree.set_input_label(self.node, label.evaluate(values)?);
        }
        if let Some(disabled) = &self.disabled {
            let value = disabled.evaluate(values, &BTreeMap::new(), None)?;
            let PulseValue::Bool(disabled) = value else {
                return Err("disabled expects bool".into());
            };
            let _ = tree.set_enabled(self.node, !disabled);
        }
        Ok(())
    }
}

fn runtime_error(error: necrosis_react::RuntimeError) -> Failure {
    format!("native pulse binding: {error:?}").into()
}
