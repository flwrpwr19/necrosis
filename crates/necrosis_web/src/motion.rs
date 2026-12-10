use std::fmt::Write;

use necrosis_diags::Span;
use necrosis_react::MotionProperty;
use necrosis_syntax::Expr;

use crate::islands;
use crate::value::{evaluate, Environment, Value};
use crate::{Program, WebError};

pub(super) const SPRING_STYLES: &str = "[data-nc-motion-spring][data-nc-motion-target=\"1\"] { translate: var(--nc-motion-distance, 48px) 0px; }\n";

pub(super) fn marker(property: MotionProperty) -> Option<&'static str> {
    match property {
        MotionProperty::Spring => Some("data-nc-motion-spring"),
        MotionProperty::Stagger => Some("data-nc-motion-stagger"),
        MotionProperty::Layout => Some("data-nc-motion-layout"),
        _ => None,
    }
}

pub(super) fn reveal(property: MotionProperty) -> Option<String> {
    let frames = property.reveal()?;
    let mut encoded = String::new();
    for (index, frame) in frames.iter().enumerate() {
        if index != 0 {
            encoded.push(',');
        }
        let _ = write!(
            encoded,
            "{}:{}:{}",
            frame.offset, frame.opacity, frame.clip_right
        );
    }
    Some(encoded)
}

pub(super) fn css(name: &str, value: &Value) -> Option<(&'static str, String)> {
    let property = MotionProperty::from_name(name)?;
    let duration = match property {
        MotionProperty::Spring => Some("--nc-motion-spring"),
        MotionProperty::Keyframes => Some("--nc-motion-keyframes"),
        MotionProperty::Stagger => Some("--nc-motion-stagger"),
        MotionProperty::Layout => Some("--nc-motion-layout"),
        _ => None,
    };
    if let (Some(property), &Value::Duration(value)) = (duration, value) {
        // The prototype schedules bounded effects and bounded exit snapshots.
        if (0.0..=10_000.0).contains(&value) {
            return Some((property, format!("{value}ms")));
        }
    }
    match (property, value) {
        (MotionProperty::Distance, Value::Length(value)) if value.is_finite() => {
            Some(("--nc-motion-distance", format!("{value}px")))
        }
        (MotionProperty::Frequency, &Value::Float(value)) if (0.1..=30.0).contains(&value) => {
            Some(("--nc-motion-frequency", value.to_string()))
        }
        (MotionProperty::Damping, &Value::Float(value)) if (0.0..=10.0).contains(&value) => {
            Some(("--nc-motion-damping", value.to_string()))
        }
        _ => None,
    }
}

pub(super) struct TargetBinding {
    pub initial: bool,
    pub compute: Option<(String, String)>,
    pub supported: bool,
}

pub(super) fn target(
    program: &Program<'_>,
    scope: &Environment,
    span: Span,
    value: &Expr,
) -> Result<TargetBinding, WebError> {
    let initial = evaluate(program, value, scope, span)?.boolean(span)?;
    let function = islands::integer(program, scope, span, value)
        .and_then(|integer| islands::function(program, &integer));
    Ok(TargetBinding {
        initial,
        supported: function.is_some(),
        compute: function
            .filter(islands::Function::has_inputs)
            .map(|function| function.encode()),
    })
}
