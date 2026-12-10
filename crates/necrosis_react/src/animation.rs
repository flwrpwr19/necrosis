use necrosis_diags::Span;
use necrosis_motion::{Reveal, RevealFrame};
use necrosis_syntax::Expr;

/// Checked motion inputs carried by a surface plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotionProperty {
    Transition,
    Spring,
    Keyframes,
    Sequence,
    Stagger,
    Layout,
    Target,
    Distance,
    Frequency,
    Damping,
}

impl MotionProperty {
    /// The launch reveal preset, shared by surface backends.
    #[must_use]
    pub fn reveal(self) -> Option<&'static [RevealFrame]> {
        matches!(self, Self::Keyframes).then_some(&Reveal::FRAMES)
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "transition" => Self::Transition,
            "motion_spring" => Self::Spring,
            "motion_keyframes" => Self::Keyframes,
            "motion_sequence" => Self::Sequence,
            "motion_stagger" => Self::Stagger,
            "motion_layout" => Self::Layout,
            "motion_target" => Self::Target,
            "motion_distance" => Self::Distance,
            "motion_frequency" => Self::Frequency,
            "motion_damping" => Self::Damping,
            _ => return None,
        })
    }
}

#[derive(Debug)]
pub struct MotionBinding {
    /// Owning element region, or the surface root.
    pub owner: Option<usize>,
    /// Region with the property's reactive dependencies.
    pub region: usize,
    pub property: MotionProperty,
    pub value: Expr,
    pub span: Span,
}
