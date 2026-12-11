use cosmic_text::Weight;
use necrosis_infer::TextStyle as CheckedTextStyle;
use necrosis_layout::Point;
use necrosis_syntax::Expr;

use crate::{ShapedText, TextError, TextStyle, TextSystem};

impl TextSystem {
    /// Shape text with the checked style from `Inferred::element_style`.
    ///
    /// A named appearance overrides base fields individually. Omitted fields
    /// inherit the caller's family, size, or line-height ratio, and weight
    /// defaults to 400. An absent appearance uses the base token.
    ///
    /// # Errors
    ///
    /// Returns an error if token metrics or layout geometry are invalid, or
    /// if there is no usable font for nonempty text.
    pub fn shape_with_token(
        &mut self,
        text: &str,
        token: &CheckedTextStyle,
        appearance: Option<&str>,
        fallback: TextStyle<'_>,
        origin: Point,
        wrap_width: Option<f32>,
    ) -> Result<ShapedText, TextError> {
        let (style, weight) = resolve(token, appearance, fallback)?;
        self.shape_weighted(text, style, weight, origin, wrap_width)
    }
}

pub(crate) fn resolve<'a>(
    token: &'a CheckedTextStyle,
    appearance: Option<&str>,
    fallback: TextStyle<'a>,
) -> Result<(TextStyle<'a>, Weight), TextError> {
    let variant = appearance.and_then(|name| token.appearances.get(name));
    let field = |name| {
        variant
            .and_then(|fields| fields.get(name))
            .or_else(|| token.base.get(name))
    };
    let family = match field("font") {
        Some(Expr::Str(family)) => family,
        None => fallback.family,
        _ => return Err(TextError::InvalidTokenField("font")),
    };
    let size = match field("size") {
        Some(Expr::Length(size, unit)) if unit == "px" => pixels(*size, "size")?,
        None => fallback.font_size,
        _ => return Err(TextError::InvalidTokenField("size")),
    };
    let weight = match field("weight") {
        Some(Expr::Int(weight @ 1..=1000)) => {
            Weight(u16::try_from(*weight).map_err(|_| TextError::InvalidTokenField("weight"))?)
        }
        None => Weight::NORMAL,
        _ => return Err(TextError::InvalidTokenField("weight")),
    };
    let line_height = match field("leading") {
        Some(Expr::Float(leading)) => pixels(f64::from(size) * leading, "leading")?,
        Some(Expr::Int(leading)) => {
            let leading =
                u32::try_from(*leading).map_err(|_| TextError::InvalidTokenField("leading"))?;
            pixels(f64::from(size) * f64::from(leading), "leading")?
        }
        None if field("size").is_none() => fallback.line_height,
        None => {
            let fallback_size = pixels(f64::from(fallback.font_size), "size")?;
            let ratio = f64::from(fallback.line_height) / f64::from(fallback_size);
            pixels(f64::from(size) * ratio, "leading")?
        }
        _ => return Err(TextError::InvalidTokenField("leading")),
    };
    Ok((
        TextStyle {
            family,
            font_size: size,
            line_height,
            color: fallback.color,
        },
        weight,
    ))
}

#[allow(clippy::cast_possible_truncation)]
fn pixels(value: f64, field: &'static str) -> Result<f32, TextError> {
    let value = value as f32;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(TextError::InvalidTokenField(field))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULTS: TextStyle<'_> = TextStyle {
        family: "fallback",
        font_size: 16.0,
        line_height: 24.0,
        color: [0, 0, 0, 255],
    };

    #[test]
    fn inherits_leading_ratio_and_resolves_face_weight() {
        let mut token = CheckedTextStyle {
            base: [("size".into(), Expr::Length(32.0, "px".into()))].into(),
            appearances: [("dark".into(), [("weight".into(), Expr::Int(700))].into())].into(),
        };
        let (style, weight) = resolve(&token, Some("dark"), DEFAULTS).unwrap();
        assert_eq!(style.family, DEFAULTS.family);
        assert!((style.line_height - 48.0).abs() < f32::EPSILON);
        assert_eq!(weight, Weight(700));
        let (_, weight) = resolve(&token, Some("missing"), DEFAULTS).unwrap();
        assert_eq!(weight, Weight::NORMAL);

        token.base.insert("leading".into(), Expr::Int(0));
        assert!(matches!(
            resolve(&token, None, DEFAULTS),
            Err(TextError::InvalidTokenField("leading"))
        ));
    }
}
