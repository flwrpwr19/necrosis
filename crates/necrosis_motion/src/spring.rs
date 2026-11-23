use std::f64::consts::TAU;
use std::time::Duration;

use crate::{MotionError, Sample};

/// A damped spring sampled from elapsed time. The duration is an explicit
/// cap at which the channel reaches its target and stops scheduling frames.
#[derive(Debug, Clone)]
pub struct Spring {
    start: f64,
    target: f64,
    initial_velocity: f64,
    angular_frequency: f64,
    damping_ratio: f64,
    duration: Duration,
}

impl Spring {
    /// Start a spring at rest. A damping ratio of one is critical damping.
    ///
    /// # Errors
    ///
    /// Returns an error for a non-finite value, non-positive frequency, or
    /// negative or non-finite damping.
    pub fn new(
        start: f32,
        target: f32,
        frequency_hz: f32,
        damping_ratio: f32,
        duration: Duration,
    ) -> Result<Self, MotionError> {
        if !start.is_finite() || !target.is_finite() {
            return Err(MotionError::NonFiniteValue);
        }
        if !frequency_hz.is_finite()
            || frequency_hz <= 0.0
            || !damping_ratio.is_finite()
            || damping_ratio < 0.0
        {
            return Err(MotionError::InvalidSpring);
        }
        Ok(Self {
            start: f64::from(start),
            target: f64::from(target),
            initial_velocity: 0.0,
            angular_frequency: f64::from(frequency_hz) * TAU,
            damping_ratio: f64::from(damping_ratio),
            duration,
        })
    }

    #[must_use]
    pub fn duration(&self) -> Duration {
        self.duration
    }

    /// Start a new segment at the current position and velocity.
    ///
    /// # Errors
    ///
    /// Returns an error if the new target is non-finite.
    pub fn retarget(&self, elapsed: Duration, target: f32) -> Result<Self, MotionError> {
        if !target.is_finite() {
            return Err(MotionError::NonFiniteValue);
        }
        let current = self.sample(elapsed);
        Ok(Self {
            start: current.value,
            target: f64::from(target),
            initial_velocity: current.velocity,
            ..self.clone()
        })
    }

    #[must_use]
    pub fn sample(&self, elapsed: Duration) -> Sample {
        if elapsed >= self.duration {
            return Sample::end(self.target);
        }
        if elapsed.is_zero() {
            return Sample {
                value: self.start,
                velocity: self.initial_velocity,
                finished: false,
            };
        }

        // Solve x'' + 2ζωx' + ω²x = 0 for the offset from the target.
        // Evaluating at elapsed time gives identical state after missed frames.
        let seconds = elapsed.as_secs_f64();
        let initial = self.start - self.target;
        let omega = self.angular_frequency;
        let damping = self.damping_ratio;
        let speed = self.initial_velocity;
        let (offset, velocity) = if damping < 1.0 {
            let rate = omega * damping;
            let frequency = omega * (1.0 - damping * damping).sqrt();
            let (sin, cos) = (frequency * seconds).sin_cos();
            let decay = (-rate * seconds).exp();
            let offset = decay * (initial * cos + (speed + rate * initial) * sin / frequency);
            let velocity =
                decay * (speed * cos - (rate * speed + omega * omega * initial) * sin / frequency);
            (offset, velocity)
        } else if damping > 1.0 {
            let sum = damping + (damping * damping - 1.0).sqrt();
            let slow = -omega / sum;
            let fast = -omega * sum;
            let fast_weight = (slow * initial - speed) / (slow - fast);
            let major = (initial - fast_weight) * (slow * seconds).exp();
            let minor = fast_weight * (fast * seconds).exp();
            (major + minor, slow * major + fast * minor)
        } else {
            let slope = speed + omega * initial;
            let decay = (-omega * seconds).exp();
            (
                decay * slope.mul_add(seconds, initial),
                decay * (speed - omega * slope * seconds),
            )
        };

        Sample {
            value: self.target + offset,
            velocity,
            finished: false,
        }
    }
}
