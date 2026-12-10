use std::time::Duration;

use crate::{Easing, Keyframe, Keyframes, MotionError, MotionPreference};

/// A reveal point with percentage offsets and opacity.
#[derive(Clone, Copy, Debug)]
pub struct RevealFrame {
    pub offset: u8,
    pub opacity: u8,
    pub clip_right: u8,
    pub easing: Easing,
}

#[derive(Clone, Debug)]
pub struct Reveal {
    opacity: Keyframes,
    clip_right: Keyframes,
}

#[derive(Clone, Copy, Debug)]
pub struct RevealSample {
    pub opacity: f64,
    /// Percentage inset from the right edge.
    pub clip_right: f64,
    pub finished: bool,
}

impl Reveal {
    pub const FRAMES: [RevealFrame; 3] = [
        RevealFrame {
            offset: 0,
            opacity: 0,
            clip_right: 100,
            easing: Easing::Linear,
        },
        RevealFrame {
            offset: 62,
            opacity: 68,
            clip_right: 12,
            easing: Easing::SmoothStep,
        },
        RevealFrame {
            offset: 100,
            opacity: 100,
            clip_right: 0,
            easing: Easing::Linear,
        },
    ];

    /// Build synchronized opacity and clip tracks from the reveal preset.
    ///
    /// # Errors
    ///
    /// Durations too short to distinguish the frame offsets are invalid.
    pub fn new(duration: Duration) -> Result<Self, MotionError> {
        let frames = if duration.is_zero() {
            &Self::FRAMES[2..]
        } else {
            &Self::FRAMES[..]
        };
        let track = |value: fn(&RevealFrame) -> f32| {
            Keyframes::new(
                frames
                    .iter()
                    .map(|frame| Keyframe {
                        at: match frame.offset {
                            0 => Duration::ZERO,
                            100 => duration,
                            offset => duration.mul_f64(f64::from(offset) / 100.0),
                        },
                        value: value(frame),
                        easing: frame.easing,
                    })
                    .collect(),
            )
        };
        Ok(Self {
            opacity: track(|frame| f32::from(frame.opacity) / 100.0)?,
            clip_right: track(|frame| f32::from(frame.clip_right))?,
        })
    }

    #[must_use]
    pub fn sample(&self, elapsed: Duration, preference: MotionPreference) -> RevealSample {
        let elapsed = match preference {
            MotionPreference::Full => elapsed,
            MotionPreference::Reduced => self.opacity.duration(),
        };
        let opacity = self.opacity.sample(elapsed);
        RevealSample {
            opacity: opacity.value,
            clip_right: self.clip_right.sample(elapsed).value,
            finished: opacity.finished,
        }
    }
}
