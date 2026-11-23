use std::time::Duration;

use crate::{MotionError, Sample};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    Linear,
    SmoothStep,
}

impl Easing {
    fn sample(self, t: f64) -> (f64, f64) {
        match self {
            Self::Linear => (t, 1.0),
            Self::SmoothStep => (t * t * (3.0 - 2.0 * t), 6.0 * t * (1.0 - t)),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Keyframe {
    pub at: Duration,
    pub value: f32,
    /// Easing for the segment that starts at this frame.
    pub easing: Easing,
}

#[derive(Debug, Clone)]
pub struct Keyframes {
    frames: Vec<Keyframe>,
    end: Keyframe,
}

impl Keyframes {
    /// Construct a track with strictly increasing times starting at zero.
    ///
    /// # Errors
    ///
    /// Returns an error for missing frames, invalid times, or non-finite values.
    pub fn new(frames: Vec<Keyframe>) -> Result<Self, MotionError> {
        let start = frames.first().ok_or(MotionError::MissingKeyframes)?;
        if !start.at.is_zero() {
            return Err(MotionError::NonZeroStart);
        }
        if frames.windows(2).any(|pair| pair[0].at >= pair[1].at) {
            return Err(MotionError::UnorderedKeyframes);
        }
        if frames.iter().any(|frame| !frame.value.is_finite()) {
            return Err(MotionError::NonFiniteValue);
        }
        let end = *frames.last().ok_or(MotionError::MissingKeyframes)?;
        Ok(Self { frames, end })
    }

    #[must_use]
    pub fn duration(&self) -> Duration {
        self.end.at
    }

    #[must_use]
    pub fn sample(&self, elapsed: Duration) -> Sample {
        if elapsed >= self.end.at {
            return Sample::end(f64::from(self.end.value));
        }

        let next = self.frames.partition_point(|frame| frame.at <= elapsed);
        let (from, to) = (&self.frames[next - 1], &self.frames[next]);
        let duration = to.at.saturating_sub(from.at).as_secs_f64();
        let (position, slope) = from
            .easing
            .sample(elapsed.saturating_sub(from.at).as_secs_f64() / duration);
        let from = f64::from(from.value);
        let delta = f64::from(to.value) - from;
        Sample {
            value: delta.mul_add(position, from),
            velocity: delta * slope / duration,
            finished: false,
        }
    }
}
