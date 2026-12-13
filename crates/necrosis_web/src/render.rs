use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::ops::Range;

use necrosis_diags::Span;
use necrosis_react::{MotionBinding, MotionProperty, RegionKind, SurfacePlan};
use necrosis_resolve::Target;
use necrosis_syntax::{ElementExpr, Expr, SurfaceBody, SurfaceDecl, SurfaceItem, WhenBlock};

use crate::css::{width_query, Sheet, Styles, WidthQuery};
use crate::value::{evaluate, template_values, Environment, Value};
use crate::{islands, motion};
use crate::{site, Options, Program, Site, WebError};

enum TextBinding {
    Pulse(usize),
    Format(String),
    Computed {
        bytes: String,
        inputs: String,
        labels: Option<[String; 2]>,
    },
}

struct GuardedStyle {
    initial: bool,
    bytes: String,
    inputs: String,
    styles: Styles,
}

struct Node {
    tag: &'static str,
    attrs: Vec<(&'static str, Option<String>)>,
    text: Option<String>,
    text_pulses: Vec<(Range<usize>, TextBinding)>,
    disabled: Option<(String, String)>,
    disabled_supported: bool,
    children: Vec<Self>,
    styles: Styles,
    queries: Vec<(WidthQuery, Styles)>,
    guarded_styles: Vec<GuardedStyle>,
    has_width_query: bool,
}

impl Node {
    fn new(tag: &'static str) -> Self {
        Self {
            tag,
            attrs: Vec::new(),
            text: None,
            text_pulses: Vec::new(),
            disabled: None,
            disabled_supported: false,
            children: Vec::new(),
            styles: Styles::new(),
            queries: Vec::new(),
            guarded_styles: Vec::new(),
            has_width_query: false,
        }
    }

    fn attribute(&mut self, name: &'static str, value: Option<String>) {
        self.attrs.retain(|(key, _)| *key != name);
        self.attrs.push((name, value));
    }

    fn take_attribute(&mut self, name: &str) -> Option<String> {
        let index = self.attrs.iter().position(|(key, _)| *key == name)?;
        self.attrs.remove(index).1
    }

    fn is_list(&self) -> bool {
        matches!(self.tag, "ol" | "ul")
    }

    fn render_style(&self, output: &mut String, sheet: &mut Sheet, in_component: bool) {
        let guarded = !self.guarded_styles.is_empty();
        if let Some(class) = sheet.class(&self.styles, &self.queries, !in_component, guarded) {
            let _ = write!(output, " class=\"{class}\"");
            if guarded {
                output.push_str(" data-nc-styles=\"");
                for (index, guard) in self.guarded_styles.iter().enumerate() {
                    sheet.guard_rule(&class, index, &guard.styles);
                    if index > 0 {
                        output.push(';');
                    }
                    let _ = write!(output, "{}|{}", guard.bytes, guard.inputs);
                }
                output.push('"');
                for (index, guard) in self.guarded_styles.iter().enumerate() {
                    if guard.initial {
                        let _ = write!(output, " data-nc-style-{index}");
                    }
                }
            }
        }
    }

    fn dialog_button(label: String, command: &str, id: &str) -> Self {
        let mut button = Self::new("button");
        button.attribute("type", Some("button".into()));
        button.attribute("command", Some(command.into()));
        button.attribute("commandfor", Some(id.into()));
        button.text = Some(label);
        button
    }

    fn dialog_controls(mut self, id: &str, span: Span) -> Result<Self, WebError> {
        let title = self
            .take_attribute("aria-label")
            .ok_or_else(|| WebError::at(span, "a web Dialog requires a nonempty label"))?;
        let trigger = self
            .take_attribute("trigger")
            .ok_or_else(|| WebError::at(span, "a web Dialog requires a nonempty trigger"))?;
        let dismiss = self
            .take_attribute("dismiss")
            .ok_or_else(|| WebError::at(span, "a web Dialog requires a nonempty dismiss label"))?;

        let heading_id = format!("{id}-title");
        let mut heading = Self::new("h2");
        heading.attribute("id", Some(heading_id.clone()));
        heading.text = Some(title);
        self.attribute("id", Some(id.to_owned()));
        self.attribute("aria-labelledby", Some(heading_id));
        self.children.insert(0, heading);
        self.children
            .push(Self::dialog_button(dismiss, "close", id));

        let mut opener = Self::dialog_button(trigger, "show-modal", id);
        opener.attribute("aria-haspopup", Some("dialog".into()));
        let mut wrapper = Self::new("div");
        wrapper.children.extend([opener, self]);
        Ok(wrapper)
    }

    fn html(
        mut self,
        output: &mut String,
        sheet: &mut Sheet,
        depth: usize,
        in_component: bool,
        interactive: bool,
    ) {
        if self.has_width_query {
            if let Some(width) = self.styles.remove("width") {
                // A container query can style descendants of its container.
                // Put the size constraint outside the node styled by `when`.
                let mut container = Self::new("div");
                container
                    .styles
                    .insert("container-type", "inline-size".into());
                container.styles.insert("width", width);
                self.styles.insert("width", "100%".into());
                self.has_width_query = false;
                container.children.push(self);
                container.html(output, sheet, depth, true, interactive);
                return;
            }
        }
        indent(output, depth);
        let _ = write!(output, "<{}", self.tag);
        for (key, value) in &self.attrs {
            let _ = write!(output, " {key}");
            if let Some(value) = value {
                output.push_str("=\"");
                escape(output, value);
                output.push('"');
            }
        }
        if interactive {
            if let Some((bytes, inputs)) = &self.disabled {
                let _ = write!(
                    output,
                    " data-nc-disabled=\"{bytes}\" data-nc-disabled-inputs=\"{inputs}\""
                );
            }
        }
        self.render_style(output, sheet, in_component);
        output.push('>');
        if self.tag == "input" {
            output.push('\n');
            return;
        }
        if let Some(text) = self.text {
            let mut start = 0;
            if interactive {
                for (range, binding) in self.text_pulses {
                    escape(output, &text[start..range.start]);
                    output.push_str("<span style=\"display:inline\"");
                    match binding {
                        TextBinding::Pulse(id) => {
                            let _ = write!(output, " data-nc-pulse=\"{id}\">");
                        }
                        TextBinding::Format(encoded) => {
                            output.push_str(" data-nc-format=\"");
                            escape(output, &encoded);
                            output.push_str("\">");
                        }
                        TextBinding::Computed {
                            bytes,
                            inputs,
                            labels,
                        } => {
                            let _ = write!(
                                output,
                                " data-nc-compute=\"{bytes}\" data-nc-inputs=\"{inputs}\""
                            );
                            if let Some([no, yes]) = labels {
                                output.push_str(" data-nc-false=\"");
                                escape_label(output, &no);
                                output.push_str("\" data-nc-true=\"");
                                escape_label(output, &yes);
                                output.push('"');
                            }
                            output.push('>');
                        }
                    }
                    escape(output, &text[range.clone()]);
                    output.push_str("</span>");
                    start = range.end;
                }
            }
            escape(output, &text[start..]);
        }
        if !self.children.is_empty() {
            output.push('\n');
            for child in self.children {
                child.html(output, sheet, depth + 1, in_component, interactive);
            }
            indent(output, depth);
        }
        let _ = writeln!(output, "</{}>", self.tag);
    }
}

fn indent(output: &mut String, depth: usize) {
    for _ in 0..depth {
        output.push_str("  ");
    }
}

fn escape(output: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(ch),
        }
    }
}

fn escape_label(output: &mut String, value: &str) {
    // HTML normalizes carriage returns and replaces NUL in attributes.
    let encoded = value
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\0', "%00");
    escape(output, &encoded);
}

struct Renderer<'a> {
    program: &'a Program<'a>,
    motion: BTreeMap<(Site, MotionProperty), &'a MotionBinding>,
    sheet: Sheet,
    active: Vec<Span>,
    expanded: usize,
    island_bytes: usize,
    computed_bytes: usize,
    visited: BTreeSet<Site>,
    pulse_text: BTreeMap<Site, BTreeSet<Site>>,
    binding_regions: BTreeMap<Site, bool>,
    lower_guards: bool,
    found_guard: bool,
}

pub(super) fn document<'a>(
    program: &'a Program<'a>,
    surface: &SurfaceDecl,
    args: &[Expr],
    span: Span,
    options: Options,
    plans: &'a [impl Borrow<SurfacePlan>],
) -> Result<String, WebError> {
    let render = |lower_guards| {
        program.calls.set(0);
        program.pulses.set(0);
        let mut renderer = Renderer::new(program, options, lower_guards, plans);
        let mut root = Node::new("main");
        renderer.surface(surface, args, span, &Environment::default(), &mut root)?;
        Ok((renderer, root))
    };
    let (mut renderer, mut root) = render(false)?;
    // Preserve lazy evaluation for static pages. Interactive pages need the
    // markup of initially hidden branches so the browser can show it later.
    if renderer.island_bytes != 0 && renderer.found_guard {
        (renderer, root) = render(true)?;
    }
    if renderer.island_bytes != 0 {
        if renderer.island_bytes + renderer.computed_bytes + islands::BOOT.len() > 49_000 {
            return Err(WebError::at(
                span,
                "web islands exceed the 50 KB transfer budget",
            ));
        }
        renderer.check_island_regions(plans)?;
    }
    let mut body = String::new();
    root.html(
        &mut body,
        &mut renderer.sheet,
        2,
        false,
        renderer.island_bytes != 0,
    );
    let mut page = String::from("<!doctype html>\n<html lang=\"en\">\n  <head>\n    <meta charset=\"utf-8\">\n    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n    <title>");
    escape(&mut page, &surface.name);
    page.push_str("</title>\n    <style>\n");
    for line in renderer.sheet.finish().lines() {
        let _ = writeln!(page, "      {line}");
    }
    page.push_str("    </style>\n  </head>\n  <body>\n");
    page.push_str(&body);
    if renderer.island_bytes != 0 {
        page.push_str("    <script type=\"module\">\n");
        page.push_str(islands::BOOT);
        page.push_str("    </script>\n");
    }
    page.push_str("  </body>\n</html>\n");
    Ok(page)
}

impl<'a> Renderer<'a> {
    fn new(
        program: &'a Program<'a>,
        options: Options,
        lower_guards: bool,
        plans: &'a [impl Borrow<SurfacePlan>],
    ) -> Self {
        Self {
            program,
            motion: plans
                .iter()
                .flat_map(|plan| plan.borrow().motion())
                .map(|binding| ((site(binding.span), binding.property), binding))
                .collect(),
            sheet: Sheet::new(options.media_query_fallback),
            active: Vec::new(),
            expanded: 0,
            island_bytes: 0,
            computed_bytes: 0,
            visited: BTreeSet::new(),
            pulse_text: BTreeMap::new(),
            binding_regions: BTreeMap::new(),
            lower_guards,
            found_guard: false,
        }
    }

    fn check_island_regions(&self, plans: &[impl Borrow<SurfacePlan>]) -> Result<(), WebError> {
        for plan in plans {
            let plan = plan.borrow();
            let mut frame = plan.frame();
            for region in plan.regions() {
                for pulse in &region.pulses {
                    frame.queue_pulse(pulse);
                }
            }
            let update = frame.flush();
            let derived: BTreeSet<_> = update
                .regions()
                .filter(|&index| plan.regions()[index].kind == RegionKind::Derived)
                .map(|index| site(plan.regions()[index].span))
                .collect();
            for index in update.regions() {
                let region = &plan.regions()[index];
                let at = site(region.span);
                if self.visited.contains(&at)
                    && region.kind != RegionKind::Derived
                    && self.binding_regions.get(&at) != Some(&true)
                    && !self.pulse_text.get(&at).is_some_and(|bindings| {
                        region
                            .derived
                            .iter()
                            .map(|&span| site(span))
                            .all(|origin| !derived.contains(&origin) || bindings.contains(&origin))
                    })
                {
                    return Err(WebError::at(
                        region.span,
                        "web islands cannot update this reactive region",
                    ));
                }
            }
        }
        Ok(())
    }

    fn surface(
        &mut self,
        surface: &SurfaceDecl,
        args: &[Expr],
        span: Span,
        caller: &Environment,
        root: &mut Node,
    ) -> Result<(), WebError> {
        let parent = self.program.enter_mount(surface, args);
        let result = self.mounted_surface(surface, args, span, caller, root);
        self.program.mount.set(parent);
        result
    }

    fn mounted_surface(
        &mut self,
        surface: &SurfaceDecl,
        args: &[Expr],
        span: Span,
        caller: &Environment,
        root: &mut Node,
    ) -> Result<(), WebError> {
        if self.active.contains(&surface.span) {
            return Err(WebError::at(
                span,
                "recursive surface construction needs the web runtime",
            ));
        }
        let mut scope = Environment {
            locals: BTreeMap::new(),
            ambient: caller.ambient.clone(),
        };
        for arg in args {
            let (param, expr) = if let Expr::NamedArgument(name, value) = arg {
                (
                    surface.params.iter().find(|param| param.name == *name),
                    value.as_ref(),
                )
            } else {
                (
                    surface
                        .params
                        .iter()
                        .find(|param| !scope.locals.contains_key(&param.name)),
                    arg,
                )
            };
            let param = param.ok_or_else(|| WebError::at(span, "invalid surface argument"))?;
            let value = evaluate(self.program, expr, caller, span)?.annotated(Some(&param.ty));
            scope.locals.insert(param.name.clone(), value);
        }
        if scope.locals.len() != surface.params.len() {
            return Err(WebError::at(span, "missing web surface arguments"));
        }
        self.active.push(surface.span);
        let result = self.body(&surface.body, scope, root, None);
        self.active.pop();
        result
    }

    fn body(
        &mut self,
        body: &SurfaceBody,
        mut scope: Environment,
        node: &mut Node,
        query: Option<&WidthQuery>,
    ) -> Result<(), WebError> {
        for item in &body.items {
            let span = item.span;
            self.visited.insert(site(span));
            match &item.node {
                SurfaceItem::Derived(derived) => {
                    let value = evaluate(self.program, &derived.value, &scope, span)?
                        .annotated(Some(&derived.ty));
                    let value = islands::derived(self.program, &scope, span, &derived.value, value);
                    scope.locals.insert(derived.name.clone(), value);
                }
                SurfaceItem::Vessel(vessel) => {
                    let init = vessel
                        .init
                        .as_ref()
                        .filter(|_| !vessel.mutable)
                        .ok_or_else(|| {
                            WebError::at(
                                span,
                                "static web vessels require an immutable initializer",
                            )
                        })?;
                    let value = evaluate(self.program, init, &scope, span)?
                        .snapshot()
                        .annotated(vessel.ty.as_ref());
                    scope.locals.insert(vessel.name.clone(), value);
                }
                SurfaceItem::Property(property) => {
                    self.property(
                        node,
                        &property.path.join("."),
                        self.program.styles.property(span, &property.value),
                        &scope,
                        span,
                        query,
                    )?;
                    if property.path.as_slice() == ["disabled"] {
                        self.record_region_binding(span, node.disabled_supported);
                    }
                }
                SurfaceItem::Element(element) => {
                    let child = self.element(element, &scope, span)?;
                    let list = node.is_list();
                    if list || query.is_some() {
                        let mut wrapper = Node::new(if list { "li" } else { "div" });
                        if let Some(query) = query {
                            let display = if list { "list-item" } else { "contents" };
                            wrapper.attribute("data-nc-branch", None);
                            wrapper.styles.insert("display", "none".into());
                            wrapper
                                .queries
                                .push((query.clone(), Styles::from([("display", display.into())])));
                        }
                        wrapper.children.push(child);
                        node.children.push(wrapper);
                    } else {
                        node.children.push(child);
                    }
                }
                SurfaceItem::Ambient(ambient) => {
                    let mut nested = scope.clone();
                    let value = evaluate(self.program, &ambient.value, &scope, span)?;
                    nested.ambient.insert(ambient.name.clone(), value);
                    self.body(&ambient.body, nested, node, query)?;
                }
                SurfaceItem::When(when) => self.when(when, &scope, node, query, span)?,
            }
        }
        Ok(())
    }

    fn when(
        &mut self,
        when: &WhenBlock,
        scope: &Environment,
        node: &mut Node,
        query: Option<&WidthQuery>,
        span: Span,
    ) -> Result<(), WebError> {
        let viewport =
            self.program.target(&["width".to_owned()], span) == Some(Target::Builtin("width"));
        if let Some(condition) = viewport.then(|| width_query(&when.condition)).flatten() {
            node.has_width_query = true;
            let combined = match query {
                Some(outer) => outer.and(&condition).ok_or_else(|| {
                    WebError::at(span, "responsive width condition has too many alternatives")
                })?,
                None => condition,
            };
            return self.body(&when.body, scope.clone(), node, Some(&combined));
        }

        let shown = evaluate(self.program, &when.condition, scope, span)?.boolean(span)?;
        let guard = if query.is_none() && when.body.items.iter().all(|item| match &item.node {
            SurfaceItem::Element(_) => true,
            SurfaceItem::Property(property) => matches!(
                property.path.as_slice(),
                [name] if matches!(name.as_str(),
                    "background" | "color" | "font" | "opacity" | "padding" | "radius" | "spacing")
            ),
            _ => false,
        }) {
            islands::integer(self.program, scope, span, &when.condition)
                .and_then(|integer| islands::function(self.program, &integer))
                .filter(islands::Function::has_inputs)
        } else {
            None
        };
        self.found_guard |= guard.is_some();
        if self.lower_guards {
            self.record_region_binding(span, guard.is_some());
            if let Some(function) = guard {
                let (bytes, inputs) = function.encode();
                let list = node.is_list();
                let mut branch = Node::new(if list { node.tag } else { "div" });
                self.body(&when.body, scope.clone(), &mut branch, None)?;
                if !branch.styles.is_empty() {
                    self.computed_bytes += bytes.len() + inputs.len();
                    node.guarded_styles.push(GuardedStyle {
                        initial: shown,
                        bytes: bytes.clone(),
                        inputs: inputs.clone(),
                        styles: std::mem::take(&mut branch.styles),
                    });
                }
                let branches = if list || branch.children.is_empty() {
                    branch.children
                } else {
                    vec![branch]
                };
                for mut branch in branches {
                    self.computed_bytes += bytes.len() + inputs.len();
                    branch.attribute("data-nc-branch", None);
                    if !shown {
                        branch.attribute("hidden", None);
                    }
                    let display = match (shown, list) {
                        (true, true) => "list-item",
                        (true, false) => "contents",
                        (false, _) => "none",
                    };
                    branch.attribute("style", Some(format!("display: {display};")));
                    branch.attribute("data-nc-when", Some(bytes.clone()));
                    branch.attribute("data-nc-inputs", Some(inputs.clone()));
                    node.children.push(branch);
                }
                return Ok(());
            }
        }
        if shown {
            self.body(&when.body, scope.clone(), node, query)?;
        }
        Ok(())
    }

    fn element(
        &mut self,
        element: &ElementExpr,
        scope: &Environment,
        span: Span,
    ) -> Result<Node, WebError> {
        self.expanded += 1;
        if self.expanded > 25_000 {
            return Err(WebError::at(
                span,
                "static web output exceeds 25000 elements",
            ));
        }
        let name = std::slice::from_ref(&element.name);
        let mut node = if let Some(declaration) = self.program.declaration(name, span) {
            let child = self
                .program
                .surfaces
                .get(&site(declaration))
                .ok_or_else(|| WebError::at(span, "expected a surface constructor"))?;
            let mut node = Node::new("div");
            self.surface(child, &element.args, span, scope, &mut node)?;
            node
        } else if let Some(Target::Builtin(name)) = self.program.target(name, span) {
            self.widget(name, &element.args, scope, span)?
        } else {
            return Err(WebError::at(span, "unresolved web element"));
        };
        let expansion = self.expanded;
        if let Some(style) = &element.style {
            let mut base = self
                .sheet
                .text_style(self.program, &style.join("."), element.span)?;
            base.append(&mut node.styles);
            node.styles = base;
        }
        if let Some(body) = &element.body {
            self.body(body, scope.clone(), &mut node, None)?;
        }
        if node.tag == "input" && !node.attrs.iter().any(|(name, _)| *name == "aria-label") {
            return Err(WebError::at(span, "a web Input requires a nonempty label"));
        }
        if node.tag == "button"
            && node
                .text
                .as_deref()
                .map_or(true, |label| label.trim().is_empty())
        {
            return Err(WebError::at(span, "a web Button requires a nonempty label"));
        }
        if node.tag == "a" {
            if !node.attrs.iter().any(|(name, _)| *name == "href") {
                return Err(WebError::at(span, "a web Link requires an href"));
            }
            if node
                .text
                .as_deref()
                .map_or(true, |text| text.trim().is_empty())
            {
                return Err(WebError::at(span, "a web Link requires nonempty text"));
            }
        }
        if node.tag == "dialog" {
            return node.dialog_controls(&format!("nc-dialog-{expansion}"), span);
        }
        Ok(node)
    }

    fn widget(
        &mut self,
        name: &str,
        args: &[Expr],
        scope: &Environment,
        span: Span,
    ) -> Result<Node, WebError> {
        let mut node = match name {
            "Text" => Node::new("span"),
            "Heading" => Node::new("h2"),
            "Paragraph" => Node::new("p"),
            "Link" => Node::new("a"),
            "Button" => {
                let mut node = Node::new("button");
                node.attrs.push(("type", Some("button".into())));
                node
            }
            "Input" => {
                let mut node = Node::new("input");
                node.attrs.push(("type", Some("text".into())));
                node
            }
            "List" => Node::new("ul"),
            "Dialog" => Node::new("dialog"),
            "Row" | "Column" => {
                let mut node = Node::new("div");
                node.styles.insert("display", "flex".into());
                node.styles.insert(
                    "flex-direction",
                    if name == "Column" { "column" } else { "row" }.into(),
                );
                node
            }
            "Grid" | "Overlay" => {
                let mut node = Node::new("div");
                node.styles.insert("display", "grid".into());
                if name == "Overlay" {
                    node.attrs.push(("data-nc-overlay", None));
                    node.styles.insert("isolation", "isolate".into());
                }
                node
            }
            "Scroll" => {
                let mut node = Node::new("div");
                node.styles.insert("overflow", "auto".into());
                node
            }
            "Spacer" => {
                let mut node = Node::new("div");
                node.attrs.push(("aria-hidden", Some("true".into())));
                node.styles.insert("flex", "1 1 auto".into());
                node
            }
            _ => {
                return Err(WebError::at(
                    span,
                    format!("unsupported web widget `{name}`"),
                ))
            }
        };
        let text_widget = matches!(name, "Text" | "Heading" | "Paragraph" | "Link");
        let mut computed = BTreeSet::new();
        for arg in args {
            let (key, value) = if let Expr::NamedArgument(name, value) = arg {
                (name.as_str(), value.as_ref())
            } else {
                (if text_widget { "text" } else { "label" }, arg)
            };
            if (text_widget && key == "text") || (name == "Button" && key == "label") {
                let text = if let (true, Expr::Str(template)) = (text_widget, value) {
                    let (text, origins) = self.live_template(template, scope, span, &mut node)?;
                    computed = origins;
                    text
                } else {
                    let value = evaluate(self.program, value, scope, span)?;
                    let text = value.display(span)?;
                    if let Value::Pulse(pulse) = value {
                        node.text_pulses
                            .push((0..text.len(), TextBinding::Pulse(pulse.id)));
                    }
                    text
                };
                node.text = Some(text);
            } else {
                self.property(&mut node, key, value, scope, span, None)?;
            }
        }
        // The plan tracks named widget arguments at the same site. Only a
        // text-only argument list proves that its bindings cover that region.
        // Properties in the widget body have independent region IDs.
        if args.len() == 1 && !node.text_pulses.is_empty() {
            self.pulse_text
                .entry(site(span))
                .and_modify(|bindings| bindings.retain(|origin| computed.contains(origin)))
                .or_insert(computed);
        }
        self.record_widget_disabled(name, args, span, node.disabled_supported);
        Ok(node)
    }

    fn record_widget_disabled(&mut self, name: &str, args: &[Expr], span: Span, supported: bool) {
        if args
            .iter()
            .any(|arg| matches!(arg, Expr::NamedArgument(key, _) if key == "disabled"))
        {
            // Widget argument reads share a region. Accept it only if the
            // remaining arguments cannot introduce another live output.
            let literal = |expr: &Expr| {
                matches!(
                    expr,
                    Expr::Str(_)
                        | Expr::Int(_)
                        | Expr::Float(_)
                        | Expr::Bool(_)
                        | Expr::Color(_)
                        | Expr::Length(..)
                ) || expr.design_token_name().is_some()
            };
            let covered = match name {
                "Button" => args.iter().all(|arg| match arg {
                    Expr::Str(_) => true,
                    Expr::NamedArgument(key, value) => {
                        matches!(key.as_str(), "disabled" | "on_press") || literal(value)
                    }
                    _ => false,
                }),
                "Input" => args.iter().all(|arg| {
                    matches!(
                        arg, Expr::NamedArgument(key, value) if key == "disabled" || literal(value)
                    )
                }),
                _ => false,
            };
            self.record_region_binding(span, covered && supported);
        }
    }

    fn record_region_binding(&mut self, span: Span, covered: bool) {
        self.binding_regions
            .entry(site(span))
            .and_modify(|previous| *previous &= covered)
            .or_insert(covered);
    }

    fn live_template(
        &mut self,
        template: &str,
        scope: &Environment,
        span: Span,
        node: &mut Node,
    ) -> Result<(String, BTreeSet<Site>), WebError> {
        let mut computed = BTreeSet::new();
        let mut text = String::new();
        for (literal, value) in template_values(template, scope, span)? {
            text.push_str(&literal);
            if let Some(value) = value {
                let start = text.len();
                text.push_str(&value.display(span)?);
                match value {
                    Value::ComputedText {
                        text: Some(program),
                        origin,
                        ..
                    } => {
                        if let Some(encoded) = program.encode(self.program) {
                            self.computed_bytes += encoded.len() * 6;
                            computed.insert(site(*origin));
                            node.text_pulses
                                .push((start..text.len(), TextBinding::Format(encoded)));
                        }
                    }
                    Value::Pulse(pulse) => node
                        .text_pulses
                        .push((start..text.len(), TextBinding::Pulse(pulse.id))),
                    Value::Computed {
                        integer: Some(integer),
                        origin,
                        labels,
                        ..
                    } => {
                        if let Some(function) = islands::function(self.program, integer) {
                            let (bytes, inputs) = function.encode();
                            self.computed_bytes += bytes.len() + inputs.len();
                            if let Some([no, yes]) = labels {
                                self.computed_bytes += 6 * (no.len() + yes.len());
                            }
                            computed.insert(site(*origin));
                            node.text_pulses.push((
                                start..text.len(),
                                TextBinding::Computed {
                                    bytes,
                                    inputs,
                                    labels: labels.clone(),
                                },
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok((text, computed))
    }

    fn press_binding(
        &mut self,
        node: &mut Node,
        value: &Expr,
        scope: &Environment,
        span: Span,
    ) -> Result<(), WebError> {
        let (writes, function) = islands::press(self.program, value, scope, span)?;
        let (bytes, inputs) = function.encode();
        let ids = writes
            .iter()
            .map(|pulse| pulse.id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mounts = writes
            .iter()
            .map(|pulse| format!("{:016x}", pulse.mount))
            .collect::<Vec<_>>()
            .join(",");
        let fields = writes
            .into_iter()
            .map(|pulse| pulse.field.unwrap_or_else(|| format!("pulse:{}", pulse.id)))
            .collect::<Vec<_>>()
            .join(",");
        self.island_bytes += bytes.len() + inputs.len() + ids.len() + fields.len() + mounts.len();
        if self.island_bytes + islands::BOOT.len() > 49_000 {
            return Err(WebError::at(
                span,
                "web islands exceed the 50 KB transfer budget",
            ));
        }
        node.attribute("data-nc-press", Some(bytes));
        node.attribute("data-nc-inputs", Some(inputs));
        node.attribute("data-nc-writes", Some(ids));
        node.attribute("data-nc-fields", Some(fields));
        node.attribute("data-nc-mounts", Some(mounts));
        Ok(())
    }

    fn property(
        &mut self,
        node: &mut Node,
        name: &str,
        value: &Expr,
        scope: &Environment,
        span: Span,
        query: Option<&WidthQuery>,
    ) -> Result<(), WebError> {
        match name {
            "on_press" if query.is_none() => self.press_binding(node, value, scope, span),
            "on_press" | "on_change" => Err(WebError::at(
                span,
                "event handlers require the web island runtime",
            )),
            "disabled" | "value" | "placeholder" | "label" | "trigger" | "dismiss" | "ordered"
            | "level" | "href" => {
                if query.is_some() {
                    return Err(WebError::at(
                        span,
                        "responsive HTML attributes require the web runtime",
                    ));
                }
                let value_at_render = evaluate(self.program, value, scope, span)?;
                let initial = match name {
                    "level" | "href" => value_at_render,
                    _ => value_at_render.snapshot(),
                };
                if name == "disabled" {
                    if let Some((bytes, inputs)) = node.disabled.take() {
                        self.computed_bytes -= bytes.len() + inputs.len();
                    }
                    let function = islands::integer(self.program, scope, span, value)
                        .and_then(|integer| islands::function(self.program, &integer));
                    node.disabled_supported = function.is_some();
                    node.disabled =
                        function
                            .filter(islands::Function::has_inputs)
                            .map(|function| {
                                let (bytes, inputs) = function.encode();
                                self.computed_bytes += bytes.len() + inputs.len();
                                (bytes, inputs)
                            });
                }
                match (name, initial) {
                    ("disabled", Value::Bool(true)) => node.attribute("disabled", None),
                    ("disabled", Value::Bool(false)) => {
                        node.attrs.retain(|(key, _)| *key != "disabled");
                    }
                    ("value", Value::String(value)) => node.attribute("value", Some(value)),
                    ("placeholder", Value::String(value)) => {
                        node.attribute("placeholder", Some(value));
                    }
                    ("label", Value::String(value)) if !value.trim().is_empty() => {
                        node.attribute("aria-label", Some(value));
                    }
                    ("trigger", Value::String(value)) if !value.trim().is_empty() => {
                        node.attribute("trigger", Some(value));
                    }
                    ("dismiss", Value::String(value)) if !value.trim().is_empty() => {
                        node.attribute("dismiss", Some(value));
                    }
                    ("level", Value::Int(level @ 1..=6)) => {
                        let index = usize::try_from(level - 1).expect("heading level is in range");
                        node.tag = ["h1", "h2", "h3", "h4", "h5", "h6"][index];
                    }
                    ("href", Value::String(value)) if link_destination(&value) => {
                        node.attribute("href", Some(value));
                    }
                    ("ordered", Value::Bool(value)) => {
                        node.tag = if value { "ol" } else { "ul" };
                    }
                    _ => {
                        return Err(WebError::at(
                            span,
                            format!("invalid static value for `{name}`"),
                        ))
                    }
                }
                Ok(())
            }
            _ if MotionProperty::from_name(name)
                .is_some_and(|motion| motion != MotionProperty::Transition) =>
            {
                self.motion_property(node, name, scope, span, query)
            }
            _ => {
                let styles = self
                    .sheet
                    .property(self.program, name, value, scope, span)?;
                if let Some(query) = query {
                    node.queries.push((query.clone(), styles));
                } else {
                    node.styles.extend(styles);
                }
                Ok(())
            }
        }
    }

    fn motion_property(
        &mut self,
        node: &mut Node,
        name: &str,
        scope: &Environment,
        span: Span,
        query: Option<&WidthQuery>,
    ) -> Result<(), WebError> {
        if query.is_some() {
            return Err(WebError::at(
                span,
                "responsive motion declarations are not supported",
            ));
        }
        let kind = MotionProperty::from_name(name)
            .ok_or_else(|| WebError::at(span, "unknown motion property"))?;
        let input = self
            .motion
            .get(&(site(span), kind))
            .ok_or_else(|| WebError::at(span, "missing checked motion binding"))?;
        match kind {
            MotionProperty::Target => {
                let target = motion::target(self.program, scope, span, &input.value)?;
                node.attribute(
                    "data-nc-motion-target",
                    Some(if target.initial { "1" } else { "0" }.into()),
                );
                // Properties declared in a body own independent reactive regions.
                if self
                    .motion
                    .get(&(site(span), kind))
                    .is_some_and(|binding| binding.owner != Some(binding.region))
                {
                    self.record_region_binding(span, target.supported);
                }
                if let Some((bytes, inputs)) = target.compute {
                    self.computed_bytes += bytes.len() + inputs.len();
                    node.attribute("data-nc-motion-compute", Some(bytes));
                    node.attribute("data-nc-motion-inputs", Some(inputs));
                } else {
                    node.attrs.retain(|(name, _)| {
                        !matches!(*name, "data-nc-motion-compute" | "data-nc-motion-inputs")
                    });
                }
            }
            MotionProperty::Sequence => {
                let sequence = evaluate(self.program, &input.value, scope, span)?.boolean(span)?;
                node.attribute(
                    "data-nc-motion-sequence",
                    Some(if sequence { "1" } else { "0" }.into()),
                );
            }
            _ => {
                let styles = self
                    .sheet
                    .property(self.program, name, &input.value, scope, span)?;
                node.styles.extend(styles);
                if let Some(marker) = motion::marker(kind) {
                    node.attribute(marker, None);
                }
                if let Some(reveal) = motion::reveal(kind) {
                    node.attribute("data-nc-motion-keyframes", Some(reveal));
                }
                self.sheet.motion_spring |= kind == MotionProperty::Spring;
            }
        }
        Ok(())
    }
}

fn link_destination(value: &str) -> bool {
    if value.is_empty()
        || value.starts_with("//")
        || value
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return false;
    }
    let first = value.split(['/', '?', '#']).next().unwrap_or_default();
    !first.contains(':') || value.starts_with("https://") || value.starts_with("http://")
}
