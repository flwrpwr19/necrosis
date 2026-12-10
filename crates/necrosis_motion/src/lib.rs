//! Backend-independent motion tracks for Necrosis surfaces.

#![deny(unsafe_code)]

mod clip;
mod keyframes;
mod spring;
mod timeline;

use std::fmt;
use std::time::Duration;

pub use clip::{Reveal, RevealFrame, RevealSample};
pub use keyframes::{Easing, Keyframe, Keyframes};
pub use spring::Spring;
pub use timeline::{Clip, MotionPreference, Timeline};

/// The state of one scalar channel at a given instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub value: f64,
    /// Channel units per second.
    pub velocity: f64,
    pub finished: bool,
}

impl Sample {
    fn end(value: f64) -> Self {
        Self {
            value,
            velocity: 0.0,
            finished: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionError {
    MissingKeyframes,
    NonZeroStart,
    UnorderedKeyframes,
    NonFiniteValue,
    InvalidSpring,
    DurationOverflow,
}

impl fmt::Display for MotionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingKeyframes => "a keyframe track needs at least one frame",
            Self::NonZeroStart => "the first keyframe must start at zero",
            Self::UnorderedKeyframes => "keyframe times must increase",
            Self::NonFiniteValue => "motion values must be finite",
            Self::InvalidSpring => "a spring needs positive frequency and nonnegative damping",
            Self::DurationOverflow => "timeline duration exceeds the supported range",
        })
    }
}

impl std::error::Error for MotionError {}

/// A track that can be scheduled independently on a timeline.
#[derive(Debug, Clone)]
pub enum Track {
    Keyframes(Keyframes),
    Spring(Spring),
}

impl Track {
    #[must_use]
    pub fn duration(&self) -> Duration {
        match self {
            Self::Keyframes(track) => track.duration(),
            Self::Spring(track) => track.duration(),
        }
    }

    #[must_use]
    pub fn sample(&self, elapsed: Duration) -> Sample {
        match self {
            Self::Keyframes(track) => track.sample(elapsed),
            Self::Spring(track) => track.sample(elapsed),
        }
    }
}

impl From<Keyframes> for Track {
    fn from(track: Keyframes) -> Self {
        Self::Keyframes(track)
    }
}

impl From<Spring> for Track {
    fn from(track: Spring) -> Self {
        Self::Spring(track)
    }
}
