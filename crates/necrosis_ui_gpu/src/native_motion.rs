use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use necrosis_layout::{NodeId, Paint, Point, Rect};
use necrosis_motion::{MotionError, MotionPreference, Reveal, Spring};

pub(crate) struct Motion {
    pub(crate) nodes: HashMap<NodeId, Actor>,
    now: Duration,
    preference: MotionPreference,
    pub(crate) active: bool,
    frame: u64,
    exits: BTreeMap<usize, Exit>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            nodes: HashMap::new(),
            now: Duration::ZERO,
            preference: MotionPreference::Full,
            active: false,
            frame: 0,
            exits: BTreeMap::new(),
        }
    }
}

struct Exit {
    paint: Vec<Paint>,
    seen: u64,
    duration: Duration,
    start: Option<Duration>,
}

pub(crate) struct Actor {
    pub(crate) spring: Duration,
    pub(crate) distance: f32,
    pub(crate) frequency: f32,
    pub(crate) damping: f32,
    pub(crate) reveal: Option<(Duration, Reveal)>,
    pub(crate) layout: Duration,
    pub(crate) stagger: Duration,
    pub(crate) sequence: bool,
    target: Option<bool>,
    segment: Option<(Duration, Spring)>,
    position: Option<Point>,
    placement: Option<(Duration, Point)>,
    entered: Option<Duration>,
    revealed: Option<Duration>,
    seen: u64,
    scheduled: Duration,
}

impl Default for Actor {
    fn default() -> Self {
        Self {
            spring: Duration::ZERO,
            distance: 48.0,
            frequency: 3.0,
            damping: 0.55,
            reveal: None,
            layout: Duration::ZERO,
            stagger: Duration::ZERO,
            sequence: false,
            target: None,
            segment: None,
            position: None,
            placement: None,
            entered: None,
            revealed: None,
            seen: 0,
            scheduled: Duration::ZERO,
        }
    }
}

impl Actor {
    pub(crate) fn set_target(&mut self, target: bool, now: Duration) -> Result<(), MotionError> {
        let to = if target { self.distance } else { 0.0 };
        if let Some(old) = self.target.filter(|&old| old != target) {
            if !self.spring.is_zero() {
                let transition = if let Some((start, segment)) = &self.segment {
                    segment.retarget(now.saturating_sub(*start), to)?
                } else {
                    let from = if old { self.distance } else { 0.0 };
                    Spring::new(from, to, self.frequency, self.damping, self.spring)?
                };
                self.segment = Some((now, transition));
            }
            if self.frame_was_visible() {
                self.revealed = Some(now);
            }
        }
        self.target = Some(target);
        Ok(())
    }

    fn frame_was_visible(&self) -> bool {
        self.seen != 0
    }

    fn layout_offset(&mut self, now: Duration, duration: Duration, position: Point) -> Point {
        let current = self.placement.map_or(Point::default(), |(start, delta)| {
            let remaining = 1.0 - fraction(now.saturating_sub(start), duration);
            Point {
                x: delta.x * remaining.powi(3),
                y: delta.y * remaining.powi(3),
            }
        });
        let previous = self.position.replace(position);
        if duration.is_zero() {
            self.placement = None;
            return Point::default();
        }
        if let Some(previous) = previous.filter(|&old| old != position) {
            let start = Point {
                x: previous.x - position.x + current.x,
                y: previous.y - position.y + current.y,
            };
            self.placement = Some((now, start));
            return start;
        }
        current
    }
}

impl Motion {
    pub(crate) fn time(&mut self, now: Duration, preference: MotionPreference) {
        self.now = now;
        self.preference = preference;
    }

    pub(crate) fn target(&mut self, node: NodeId, target: bool) -> Result<(), MotionError> {
        self.nodes
            .entry(node)
            .or_default()
            .set_target(target, self.now)
    }

    pub(crate) fn begin_frame(&mut self) {
        self.frame += 1;
        self.active = false;
        for actor in self.nodes.values_mut() {
            actor.scheduled = Duration::ZERO;
        }
    }

    pub(crate) fn capture(&mut self, node: NodeId, parent: Option<NodeId>, paint: &[Paint]) {
        let duration = parent
            .and_then(|id| self.nodes.get(&id))
            .map_or(Duration::ZERO, |actor| actor.layout);
        if duration.is_zero() || self.preference == MotionPreference::Reduced {
            return;
        }
        if self.exits.len() >= 32 && !self.exits.contains_key(&node.index()) {
            return;
        }
        self.exits.insert(
            node.index(),
            Exit {
                paint: paint.to_vec(),
                seen: self.frame,
                duration,
                start: None,
            },
        );
    }

    pub(crate) fn finish_frame(&mut self, paint: &mut Vec<Paint>) {
        if self.preference == MotionPreference::Reduced {
            self.exits.clear();
            return;
        }
        self.exits.retain(|_, exit| {
            if exit.seen == self.frame {
                return true;
            }
            let start = *exit.start.get_or_insert(self.now);
            let opacity = 1.0 - fraction(self.now.saturating_sub(start), exit.duration);
            if opacity <= 0.0 || exit.paint.is_empty() {
                return false;
            }
            let mut trail = exit.paint.clone();
            fade(&mut trail, opacity);
            paint.extend(trail);
            self.active = true;
            true
        });
    }

    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn sample(
        &mut self,
        id: NodeId,
        parent: Option<NodeId>,
        mut bounds: Rect,
        local_origin: Point,
    ) -> Effect {
        let reveal_duration = self
            .nodes
            .get(&id)
            .and_then(|actor| (actor.seen + 1 != self.frame).then_some(actor.reveal.as_ref()?.0));
        let (layout, delay) = parent.and_then(|id| self.nodes.get_mut(&id)).map_or(
            (Duration::ZERO, Duration::ZERO),
            |group| {
                let delay = group.scheduled;
                if let Some(duration) = reveal_duration {
                    group.scheduled = delay.saturating_add(group.stagger);
                    if group.sequence {
                        group.scheduled = group.scheduled.saturating_add(duration);
                    }
                }
                (group.layout, delay)
            },
        );
        if !self.nodes.contains_key(&id) && layout.is_zero() {
            return Effect {
                bounds,
                opacity: 1.0,
                clip: 0.0,
            };
        }
        let actor = self.nodes.entry(id).or_default();
        let previous_frame = std::mem::replace(&mut actor.seen, self.frame);
        if previous_frame + 1 != self.frame {
            actor.position = None;
            actor.placement = None;
            actor.revealed = Some(self.now.saturating_add(delay));
            actor.entered = Some(self.now);
        }
        let layout = if self.preference == MotionPreference::Reduced {
            Duration::ZERO
        } else {
            layout
        };
        let offset = actor.layout_offset(self.now, layout, local_origin);
        bounds.origin.x += offset.x;
        bounds.origin.y += offset.y;
        self.active |= offset != Point::default();
        let to = if !actor.spring.is_zero() && actor.target == Some(true) {
            actor.distance
        } else {
            0.0
        };
        bounds.origin.x += match &actor.segment {
            Some((start, track)) if self.preference == MotionPreference::Full => {
                let sample = track.sample(self.now.saturating_sub(*start));
                self.active |= !sample.finished;
                sample.value as f32
            }
            _ => {
                actor.segment = None;
                to
            }
        };
        let reveal = actor.reveal.as_ref().zip(actor.revealed);
        let (mut opacity, clip) = reveal.map_or((1.0, 0.0), |((_, track), start)| {
            let sample = track.sample(self.now.saturating_sub(start), self.preference);
            self.active |= !sample.finished;
            (sample.opacity as f32, sample.clip_right as f32 / 100.0)
        });
        if let Some(start) = actor.entered {
            let entry = fraction(self.now.saturating_sub(start), layout);
            self.active |= entry < 1.0;
            opacity *= entry;
        }
        Effect {
            bounds,
            opacity,
            clip,
        }
    }
}

pub(crate) struct Effect {
    pub(crate) bounds: Rect,
    opacity: f32,
    clip: f32,
}

impl Effect {
    pub(crate) fn paint(self, mut paint: Vec<Paint>) -> Vec<Paint> {
        if self.opacity == 0.0 || self.clip >= 1.0 {
            return Vec::new();
        }
        if self.opacity < 1.0 {
            fade(&mut paint, self.opacity);
        }
        if self.clip > 0.0 && !paint.is_empty() {
            let mut bounds = self.bounds;
            bounds.size.width *= 1.0 - self.clip;
            paint = vec![Paint::Clip {
                bounds,
                radius: 0.0,
                children: paint,
            }];
        }
        paint
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn fade(paint: &mut [Paint], opacity: f32) {
    let alpha = |color: &mut [u8; 4]| color[3] = (f32::from(color[3]) * opacity).round() as u8;
    for command in paint {
        match command {
            Paint::Quad { color, .. }
            | Paint::BlurredQuad { color, .. }
            | Paint::GlyphRun { color, .. } => alpha(color),
            Paint::GradientQuad {
                start_color,
                end_color,
                ..
            } => {
                alpha(start_color);
                alpha(end_color);
            }
            Paint::Clip { children, .. } => fade(children, opacity),
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
fn fraction(elapsed: Duration, duration: Duration) -> f32 {
    if elapsed >= duration {
        1.0
    } else {
        (elapsed.as_secs_f64() / duration.as_secs_f64()) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use necrosis_layout::{LayoutStyle, LayoutTree, Size};

    const BOUNDS: Rect = Rect {
        origin: Point { x: 0.0, y: 0.0 },
        size: Size {
            width: 200.0,
            height: 40.0,
        },
    };

    #[test]
    fn retargeting_keeps_position_and_reduced_motion_snaps_to_destination() {
        let node = LayoutTree::new(LayoutStyle::default()).root();
        let mut motion = Motion::default();
        motion.nodes.entry(node).or_default().spring = Duration::from_millis(560);
        motion.target(node, false).unwrap();
        motion.target(node, true).unwrap();
        let now = Duration::from_millis(100);
        motion.time(now, MotionPreference::Full);
        let before = motion.sample(node, None, BOUNDS, BOUNDS.origin).bounds;
        assert!(before.origin.x > 0.0);
        motion.target(node, false).unwrap();
        assert_eq!(
            motion.sample(node, None, BOUNDS, BOUNDS.origin).bounds,
            before
        );
        motion.time(now, MotionPreference::Reduced);
        assert_eq!(
            motion.sample(node, None, BOUNDS, BOUNDS.origin).bounds,
            BOUNDS
        );
    }

    #[test]
    fn sequence_delays_reveal_and_animates_child_layout_changes() {
        let mut tree = LayoutTree::new(LayoutStyle::default());
        let root = tree.root();
        let first = tree.append(root, LayoutStyle::default()).unwrap();
        let second = tree.append(root, LayoutStyle::default()).unwrap();
        let tail = tree.append(root, LayoutStyle::default()).unwrap();
        let mut motion = Motion::default();
        let group = motion.nodes.entry(root).or_default();
        group.sequence = true;
        group.stagger = Duration::from_millis(75);
        group.layout = Duration::from_millis(240);
        let duration = Duration::from_millis(300);
        for node in [first, second] {
            motion.nodes.entry(node).or_default().reveal =
                Some((duration, Reveal::new(duration).unwrap()));
        }
        motion.begin_frame();
        motion.sample(tail, Some(root), BOUNDS, BOUNDS.origin);
        let expanded = Rect {
            origin: Point { x: 0.0, y: 100.0 },
            ..BOUNDS
        };
        motion.time(Duration::from_millis(10), MotionPreference::Full);
        motion.begin_frame();
        motion.sample(first, Some(root), BOUNDS, BOUNDS.origin);
        motion.sample(second, Some(root), BOUNDS, BOUNDS.origin);
        assert_eq!(
            motion
                .sample(tail, Some(root), expanded, expanded.origin)
                .bounds,
            BOUNDS
        );
        motion.time(Duration::from_millis(320), MotionPreference::Full);
        motion.begin_frame();
        assert!(
            motion
                .sample(first, Some(root), BOUNDS, BOUNDS.origin)
                .clip
                .abs()
                < f32::EPSILON
        );
        assert!(
            motion
                .sample(second, Some(root), BOUNDS, BOUNDS.origin)
                .clip
                >= 1.0
        );
        assert_eq!(
            motion
                .sample(tail, Some(root), expanded, expanded.origin)
                .bounds,
            expanded
        );
        motion.time(Duration::from_millis(320), MotionPreference::Reduced);
        assert!(
            motion
                .sample(second, Some(root), BOUNDS, BOUNDS.origin)
                .clip
                .abs()
                < f32::EPSILON
        );
    }
}
