use std::collections::BTreeSet;

use necrosis_diags::{nearby_name, Span};
use necrosis_resolve::Target;
use necrosis_syntax::{ElementExpr, Expr};

use super::Checker;
use crate::Ty;

const STYLE: &[(&str, Ty)] = &[
    ("background", Ty::Color),
    ("color", Ty::Color),
    ("font", Ty::TextStyle),
    ("width", Ty::Length),
    ("height", Ty::Length),
    ("padding", Ty::Length),
    ("radius", Ty::Length),
    ("opacity", Ty::Float),
    ("transition", Ty::Duration),
    ("motion_spring", Ty::Duration),
    ("motion_keyframes", Ty::Duration),
    ("motion_sequence", Ty::Bool),
    ("motion_stagger", Ty::Duration),
    ("motion_layout", Ty::Duration),
    ("motion_target", Ty::Bool),
    ("motion_distance", Ty::Length),
    ("motion_frequency", Ty::Float),
    ("motion_damping", Ty::Float),
];
const STACK: &[(&str, Ty)] = &[("spacing", Ty::Length), ("align", Ty::Str)];
const GRID: &[(&str, Ty)] = &[
    ("spacing", Ty::Length),
    ("columns", Ty::Int),
    ("rows", Ty::Int),
];
const BUTTON: &[(&str, Ty)] = &[("disabled", Ty::Bool)];
const HEADING: &[(&str, Ty)] = &[("level", Ty::Int)];
const LINK: &[(&str, Ty)] = &[("href", Ty::Str)];
const LIST: &[(&str, Ty)] = &[("ordered", Ty::Bool)];
const DIALOG: &[(&str, Ty)] = &[("trigger", Ty::Str), ("dismiss", Ty::Str)];
const INPUT: &[(&str, Ty)] = &[
    ("label", Ty::Str),
    ("value", Ty::Str),
    ("placeholder", Ty::Str),
    ("disabled", Ty::Bool),
];

#[derive(Clone, Copy)]
pub(super) struct Widget<'a> {
    pub(super) name: &'a str,
    properties: &'static [(&'static str, Ty)],
    required: Option<&'static str>,
    event: Option<(&'static str, &'static [Ty])>,
    children: bool,
}

impl<'a> Widget<'a> {
    fn builtin(name: &'a str) -> Option<Self> {
        let mut widget = Self {
            name,
            properties: &[],
            required: None,
            event: None,
            children: false,
        };
        match name {
            "Text" | "Paragraph" | "Heading" | "Link" => {
                widget.required = Some("text");
                widget.properties = match name {
                    "Heading" => HEADING,
                    "Link" => LINK,
                    _ => &[],
                };
            }
            "Button" => {
                widget.properties = BUTTON;
                widget.required = Some("label");
                widget.event = Some(("on_press", &[]));
            }
            "Input" => {
                widget.properties = INPUT;
                widget.event = Some(("on_change", &[Ty::Str]));
            }
            "Row" | "Column" => {
                widget.properties = STACK;
                widget.children = true;
            }
            "Grid" => {
                widget.properties = GRID;
                widget.children = true;
            }
            "Scroll" | "Overlay" => widget.children = true,
            "List" => {
                widget.properties = LIST;
                widget.children = true;
            }
            "Dialog" => {
                widget.properties = DIALOG;
                widget.required = Some("label");
                widget.children = true;
            }
            "Spacer" => {}
            _ => return None,
        }
        Some(widget)
    }

    pub(super) fn accepts_children(self) -> bool {
        self.children
    }
}

fn style_properties(
    widget: Option<Widget<'_>>,
) -> impl Iterator<Item = &'static (&'static str, Ty)> + Clone {
    STYLE
        .iter()
        .chain(widget.map_or(&[][..], |widget| widget.properties))
}

/// Properties accepted by the checker in a surface body or widget constructor.
#[must_use]
pub fn widget_properties(
    name: Option<&str>,
    constructor: bool,
    positional: bool,
) -> Vec<(&'static str, Ty)> {
    let widget = name.and_then(Widget::builtin);
    if constructor && widget.is_none() {
        return Vec::new();
    }
    let required = widget.and_then(|widget| widget.required);
    let event = widget.and_then(|widget| widget.event);
    let mut properties: Vec<_> = style_properties(widget).cloned().collect();
    if let Some(name) = required.filter(|_| constructor && !positional) {
        properties.push((name, Ty::Str));
    }
    if let Some((name, params)) = event {
        properties.push((name, Ty::Function(params.to_vec(), Box::new(Ty::Void))));
    }
    if constructor && positional {
        properties.retain(|&(name, _)| Some(name) != required);
    }
    properties
}

impl Checker<'_> {
    pub(super) fn widget(&mut self, element: &ElementExpr, span: Span) -> Option<Widget<'static>> {
        let target = self.target(std::slice::from_ref(&element.name), span);
        if let Some(Target::Symbol(id)) = target {
            if self.surface_parameters.contains_key(&id.0) {
                self.construct_surface(id, &element.args, span, None);
                return None;
            }
        }
        let Some(widget) = target.and_then(|target| match target {
            Target::Builtin(name) => Widget::builtin(name),
            _ => None,
        }) else {
            self.type_lesion(
                "E405",
                span,
                format!("`{}` is not a widget or surface", element.name),
                None,
            );
            return None;
        };
        let mut provided = BTreeSet::new();
        for arg in &element.args {
            let (name, value) = if let Expr::NamedArgument(name, value) = arg {
                (Some(name.as_str()), value.as_ref())
            } else {
                (widget.required.filter(|name| !provided.contains(name)), arg)
            };
            if let Some(name) = name {
                if provided.insert(name) {
                    if widget.required == Some(name) {
                        let actual = if name == "text" {
                            self.text_argument(value, span)
                        } else {
                            self.expr(value, span, None)
                        };
                        self.check_pair(Some(&Ty::Str), actual.as_ref(), span, None);
                    } else {
                        self.widget_property(Some(widget), name, value, span);
                    }
                } else {
                    self.type_lesion("E405", span, format!("duplicate argument `{name}`"), None);
                }
            } else {
                self.type_lesion(
                    "E405",
                    span,
                    format!("unexpected positional argument to `{}`", widget.name),
                    None,
                );
            }
        }
        if let Some(required) = widget.required.filter(|name| !provided.contains(name)) {
            self.type_lesion("E405", span, format!("missing argument `{required}`"), None);
        }
        if widget.name == "Dialog" {
            for (required, _) in DIALOG {
                if !provided.contains(required) {
                    self.type_lesion("E405", span, format!("missing argument `{required}`"), None);
                }
            }
        }
        Some(widget)
    }

    pub(super) fn widget_property(
        &mut self,
        widget: Option<Widget<'_>>,
        name: &str,
        value: &Expr,
        span: Span,
    ) {
        let event = widget.and_then(|widget| widget.event);
        if let Some((_, params)) = event.filter(|(event, _)| *event == name) {
            let actual = if let Expr::Closure(params, body) = value {
                self.surface_event_closure(params, body)
            } else {
                self.expr(value, span, None)
            };
            let expected = Ty::Function(params.to_vec(), Box::new(Ty::Void));
            self.check_pair(Some(&expected), actual.as_ref(), span, None);
            return;
        }
        let properties = style_properties(widget);
        if let Some((_, expected)) = properties.clone().find(|(property, _)| *property == name) {
            let actual = self.expr(value, span, None);
            self.check_pair(Some(expected), actual.as_ref(), span, None);
            return;
        }
        let suggestion = nearby_name(
            name,
            properties
                .map(|&(name, _)| name)
                .chain(event.map(|(name, _)| name)),
        );
        self.type_lesion("E405", span, format!("unknown property `{name}`"), None);
        if let Some((lesion, suggestion)) = self.lesions.last_mut().zip(suggestion) {
            lesion.prognosis = Some(format!("did you mean `{suggestion}`?"));
        }
    }
}
