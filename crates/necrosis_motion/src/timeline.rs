use std::time::Duration;

use crate::{MotionError, Sample, Track};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionPreference {
    Full,
    /// Collapse the schedule so its final visual state is available immediately.
    Reduced,
}

/// One independent channel and its offset into the timeline.
#[derive(Debug, Clone)]
pub struct Clip {
    start: Duration,
    track: Track,
}

impl Clip {
    #[must_use]
    pub fn start(&self) -> Duration {
        self.start
    }

    /// Sample in timeline coordinates. Full motion yields no sample until
    /// the clip starts. Reduced motion exposes the final state at once.
    #[must_use]
    pub fn sample(&self, elapsed: Duration, preference: MotionPreference) -> Option<Sample> {
        let local = match preference {
            MotionPreference::Full => elapsed.checked_sub(self.start)?,
            MotionPreference::Reduced => self.track.duration(),
        };
        Some(self.track.sample(local))
    }
}

#[derive(Debug, Default, Clone)]
pub struct Timeline {
    clips: Vec<Clip>,
    end: Duration,
}

impl Timeline {
    /// Start every track at time zero.
    #[must_use]
    pub fn parallel(tracks: Vec<Track>) -> Self {
        let end = tracks.iter().map(Track::duration).max().unwrap_or_default();
        let clips = tracks
            .into_iter()
            .map(|track| Clip {
                start: Duration::ZERO,
                track,
            })
            .collect();
        Self { clips, end }
    }

    /// Schedule each track after the previous one finishes.
    ///
    /// # Errors
    ///
    /// Returns an error if the total duration overflows.
    pub fn sequence(tracks: Vec<Track>) -> Result<Self, MotionError> {
        Self::schedule(tracks, None)
    }

    /// Schedule tracks at equally spaced offsets. Clips may overlap.
    ///
    /// # Errors
    ///
    /// Returns an error if a clip's start or end overflows.
    pub fn stagger(tracks: Vec<Track>, interval: Duration) -> Result<Self, MotionError> {
        Self::schedule(tracks, Some(interval))
    }

    fn schedule(tracks: Vec<Track>, interval: Option<Duration>) -> Result<Self, MotionError> {
        let mut result = Self::default();
        let mut start = Duration::ZERO;
        let count = tracks.len();
        for (index, track) in tracks.into_iter().enumerate() {
            let duration = track.duration();
            let end = start
                .checked_add(duration)
                .ok_or(MotionError::DurationOverflow)?;
            result.end = result.end.max(end);
            result.clips.push(Clip { start, track });
            if index + 1 < count {
                start = start
                    .checked_add(interval.unwrap_or(duration))
                    .ok_or(MotionError::DurationOverflow)?;
            }
        }
        Ok(result)
    }

    #[must_use]
    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    #[must_use]
    pub fn duration(&self, preference: MotionPreference) -> Duration {
        match preference {
            MotionPreference::Full => self.end,
            MotionPreference::Reduced => Duration::ZERO,
        }
    }
}
