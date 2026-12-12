use std::time::Duration;

use necrosis_motion::{
    Easing, Keyframe, Keyframes, MotionError, MotionPreference, Spring, Timeline,
};

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-8,
        "expected {expected}, got {actual}"
    );
}

fn linear(duration: Duration, target: f32) -> Keyframes {
    Keyframes::new(vec![
        Keyframe {
            at: Duration::ZERO,
            value: 0.0,
            easing: Easing::Linear,
        },
        Keyframe {
            at: duration,
            value: target,
            easing: Easing::Linear,
        },
    ])
    .unwrap()
}

#[test]
fn keyframes_interpolate_and_stop_at_the_last_frame() {
    let track = linear(ms(200), 10.0);
    near(track.sample(ms(50)).value, 2.5);
    near(track.sample(ms(50)).velocity, 50.0);
    assert!(!track.sample(ms(199)).finished);
    let end = track.sample(ms(250));
    near(end.value, 10.0);
    near(end.velocity, 0.0);
    assert!(end.finished);
}

#[test]
fn keyframe_order_and_numbers_are_validated() {
    for (frames, error) in [
        (vec![], MotionError::MissingKeyframes),
        (
            vec![Keyframe {
                at: ms(1),
                value: 0.0,
                easing: Easing::Linear,
            }],
            MotionError::NonZeroStart,
        ),
        (
            vec![Keyframe {
                at: Duration::ZERO,
                value: f32::NAN,
                easing: Easing::Linear,
            }],
            MotionError::NonFiniteValue,
        ),
        (
            vec![
                Keyframe {
                    at: Duration::ZERO,
                    value: 0.0,
                    easing: Easing::Linear
                };
                2
            ],
            MotionError::UnorderedKeyframes,
        ),
    ] {
        assert_eq!(Keyframes::new(frames).unwrap_err(), error);
    }
}

#[test]
fn retargeting_preserves_the_position_and_velocity() {
    let spring = Spring::new(0.0, 10.0, 2.0, 0.6, ms(750)).unwrap();
    let before = spring.sample(ms(90));
    let new = spring.retarget(ms(90), -5.0).unwrap();
    let after = new.sample(Duration::ZERO);
    near(after.value, before.value);
    near(after.velocity, before.velocity);
    assert!(after.velocity.abs() > 1.0);
    near(new.sample(ms(750)).value, -5.0);
}

#[test]
fn springs_sample_independently_of_frame_rate_in_all_damping_regimes() {
    for damping in [0.3, 1.0, 1.7] {
        let spring = Spring::new(0.0, 1.0, 3.0, damping, ms(900)).unwrap();
        near(spring.sample(Duration::ZERO).value, 0.0);
        let first = spring.sample(ms(120));
        for elapsed in (0..120).step_by(7) {
            assert!(!spring.sample(ms(elapsed)).finished);
        }
        assert_eq!(spring.sample(ms(120)), first);
        assert!(first.value.is_finite() && first.velocity.is_finite());
        let end = spring.sample(ms(900));
        near(end.value, 1.0);
        near(end.velocity, 0.0);
        assert!(end.finished);
    }
}

#[test]
fn timelines_schedule_sequence_parallel_and_stagger() {
    let tracks = || vec![linear(ms(100), 1.0).into(), linear(ms(150), 2.0).into()];
    let sequence = Timeline::sequence(tracks()).unwrap();
    assert_eq!(sequence.duration(MotionPreference::Full), ms(250));
    assert!(sequence.clips()[1]
        .sample(ms(99), MotionPreference::Full)
        .is_none());
    near(
        sequence.clips()[1]
            .sample(ms(175), MotionPreference::Full)
            .unwrap()
            .value,
        1.0,
    );

    let parallel = Timeline::parallel(tracks());
    assert_eq!(parallel.duration(MotionPreference::Full), ms(150));
    assert_eq!(parallel.clips()[1].start(), Duration::ZERO);

    let stagger = Timeline::stagger(tracks(), ms(40)).unwrap();
    assert_eq!(stagger.clips()[1].start(), ms(40));
    assert_eq!(stagger.duration(MotionPreference::Full), ms(190));
}

#[test]
fn reduced_motion_completes_even_delayed_tracks_immediately() {
    let timeline = Timeline::sequence(vec![
        linear(ms(100), 1.0).into(),
        linear(ms(150), 2.0).into(),
    ])
    .unwrap();
    assert_eq!(timeline.duration(MotionPreference::Reduced), Duration::ZERO);
    let sample = timeline.clips()[1]
        .sample(Duration::ZERO, MotionPreference::Reduced)
        .unwrap();
    assert!(sample.finished);
    near(sample.value, 2.0);
}

#[test]
fn smoothstep_has_zero_velocity_at_the_start_and_eases_into_the_target() {
    let track = Keyframes::new(vec![
        Keyframe {
            at: Duration::ZERO,
            value: 0.0,
            easing: Easing::SmoothStep,
        },
        Keyframe {
            at: ms(100),
            value: 1.0,
            easing: Easing::Linear,
        },
    ])
    .unwrap();
    near(track.sample(Duration::ZERO).velocity, 0.0);
    near(track.sample(ms(25)).value, 0.15625);
    near(track.sample(ms(50)).velocity, 15.0);
    near(track.sample(ms(100)).velocity, 0.0);
}

#[test]
fn spring_velocity_matches_the_derivative_of_position() {
    let center = ms(110);
    let offset = Duration::from_micros(20);
    for damping in [0.2, 1.0, 2.0] {
        let spring = Spring::new(2.0, 8.0, 3.0, damping, ms(900)).unwrap();
        let derivative = (spring.sample(center + offset).value
            - spring.sample(center.checked_sub(offset).unwrap()).value)
            / (offset.as_secs_f64() * 2.0);
        let sampled = spring.sample(center).velocity;
        assert!(
            (sampled - derivative).abs() < 0.001,
            "{sampled} differs from {derivative}"
        );
    }
}

#[test]
fn spring_settings_and_retargets_reject_non_finite_values() {
    assert_eq!(
        Spring::new(0.0, 1.0, 0.0, 0.8, ms(100)).unwrap_err(),
        MotionError::InvalidSpring
    );
    assert_eq!(
        Spring::new(0.0, 1.0, 2.0, -0.1, ms(100)).unwrap_err(),
        MotionError::InvalidSpring
    );
    let spring = Spring::new(0.0, 1.0, 2.0, 0.8, ms(100)).unwrap();
    assert_eq!(
        spring.retarget(ms(25), f32::INFINITY).unwrap_err(),
        MotionError::NonFiniteValue
    );
}

#[test]
fn timelines_reject_duration_overflow_without_overflowing_the_last_offset() {
    let tracks = || vec![linear(Duration::MAX, 1.0).into(), linear(ms(1), 2.0).into()];
    assert_eq!(
        Timeline::sequence(tracks()).unwrap_err(),
        MotionError::DurationOverflow
    );
    assert_eq!(
        Timeline::stagger(tracks(), Duration::MAX).unwrap_err(),
        MotionError::DurationOverflow
    );

    let one = Timeline::stagger(vec![linear(ms(10), 1.0).into()], Duration::MAX).unwrap();
    assert_eq!(one.duration(MotionPreference::Full), ms(10));
}

#[test]
fn timelines_can_combine_springs_and_keyframes() {
    let spring = Spring::new(0.0, 1.0, 3.0, 0.65, ms(600)).unwrap();
    let timeline = Timeline::parallel(vec![spring.into(), linear(ms(100), 1.0).into()]);
    assert_eq!(timeline.duration(MotionPreference::Full), ms(600));
    assert!(
        !timeline.clips()[0]
            .sample(ms(100), MotionPreference::Full)
            .unwrap()
            .finished
    );
    assert!(
        timeline.clips()[1]
            .sample(ms(100), MotionPreference::Full)
            .unwrap()
            .finished
    );
}

#[test]
fn reveal_pairs_opacity_and_clip_tracks_at_the_same_offsets() {
    use necrosis_motion::Reveal;
    let reveal = Reveal::new(ms(500)).unwrap();
    let start = reveal.sample(Duration::ZERO, MotionPreference::Full);
    near(start.opacity, 0.0);
    near(start.clip_right, 100.0);
    let middle = reveal.sample(ms(310), MotionPreference::Full);
    assert!((middle.opacity - 0.68).abs() < 1e-6);
    near(middle.clip_right, 12.0);
    let reduced = reveal.sample(Duration::ZERO, MotionPreference::Reduced);
    near(reduced.opacity, 1.0);
    near(reduced.clip_right, 0.0);
    assert!(reduced.finished);
}

#[test]
fn single_keyframe_is_a_finished_constant() {
    let track = Keyframes::new(vec![Keyframe {
        at: Duration::ZERO,
        value: -4.0,
        easing: Easing::SmoothStep,
    }])
    .unwrap();
    assert_eq!(track.duration(), Duration::ZERO);
    let sample = track.sample(Duration::MAX);
    assert!(sample.finished);
    near(sample.value, -4.0);
    near(sample.velocity, 0.0);
}

#[test]
fn interior_keyframe_uses_the_outgoing_segment_velocity() {
    let track = Keyframes::new(vec![
        Keyframe {
            at: ms(0),
            value: 0.0,
            easing: Easing::Linear,
        },
        Keyframe {
            at: ms(100),
            value: 1.0,
            easing: Easing::Linear,
        },
        Keyframe {
            at: ms(200),
            value: -1.0,
            easing: Easing::SmoothStep,
        },
    ])
    .unwrap();
    near(track.sample(ms(99)).velocity, 10.0);
    let boundary = track.sample(ms(100));
    near(boundary.value, 1.0);
    near(boundary.velocity, -20.0);
    assert!(!boundary.finished);
}

#[test]
fn descending_smoothstep_has_negative_velocity() {
    let track = Keyframes::new(vec![
        Keyframe {
            at: ms(0),
            value: 3.0,
            easing: Easing::SmoothStep,
        },
        Keyframe {
            at: ms(500),
            value: -1.0,
            easing: Easing::Linear,
        },
    ])
    .unwrap();
    let sample = track.sample(ms(250));
    near(sample.value, 1.0);
    near(sample.velocity, -12.0);
    assert!(!sample.finished);
}

#[test]
fn constant_segment_holds_value_until_finished() {
    let track = Keyframes::new(vec![
        Keyframe {
            at: ms(0),
            value: 8.0,
            easing: Easing::Linear,
        },
        Keyframe {
            at: ms(150),
            value: 8.0,
            easing: Easing::Linear,
        },
    ])
    .unwrap();
    near(track.sample(ms(149)).value, 8.0);
    near(track.sample(ms(149)).velocity, 0.0);
    assert!(!track.sample(ms(149)).finished);
    assert!(track.sample(ms(150)).finished);
}

#[test]
fn undamped_spring_crosses_target_then_reverses_at_overshoot() {
    let spring = Spring::new(0.0, 10.0, 1.0, 0.0, ms(1500)).unwrap();
    near(spring.sample(ms(250)).value, 10.0);
    near(
        spring.sample(ms(250)).velocity,
        10.0 * std::f64::consts::TAU,
    );
    near(spring.sample(ms(500)).value, 20.0);
    near(spring.sample(ms(500)).velocity, 0.0);
    assert!(spring.sample(ms(501)).velocity < 0.0);
}

#[test]
fn critical_spring_approaches_a_lower_target_without_overshoot() {
    let spring = Spring::new(5.0, 1.0, 2.0, 1.0, ms(500)).unwrap();
    let positions = [ms(40), ms(80), ms(160)].map(|at| spring.sample(at).value);
    assert!(5.0 > positions[0] && positions[0] > positions[1]);
    assert!(positions[1] > positions[2] && positions[2] > 1.0);
    assert!(spring.sample(ms(80)).velocity < 0.0);
}

#[test]
fn spring_with_equal_endpoints_remains_at_rest() {
    let sample = Spring::new(-2.0, -2.0, 2.0, 1.5, ms(500))
        .unwrap()
        .sample(ms(123));
    near(sample.value, -2.0);
    near(sample.velocity, 0.0);
    assert!(!sample.finished);
}

#[test]
fn zero_duration_spring_exposes_its_target_immediately() {
    let spring = Spring::new(-2.0, 4.0, 1.0, 1.0, Duration::ZERO).unwrap();
    let sample = spring.sample(Duration::ZERO);
    near(sample.value, 4.0);
    near(sample.velocity, 0.0);
    assert!(sample.finished);
}

#[test]
fn retargeting_a_finished_spring_restarts_at_rest() {
    let spring = Spring::new(2.0, 3.0, 2.0, 0.3, ms(80)).unwrap();
    let redirected = spring.retarget(ms(200), -4.0).unwrap();
    assert_eq!(redirected.duration(), ms(80));
    let start = redirected.sample(Duration::ZERO);
    near(start.value, 3.0);
    near(start.velocity, 0.0);
    assert!(!start.finished);
    assert!(redirected.sample(ms(40)).velocity < 0.0);
}

#[test]
fn empty_timeline_schedules_have_no_duration_or_clips() {
    for timeline in [
        Timeline::parallel(vec![]),
        Timeline::sequence(vec![]).unwrap(),
        Timeline::stagger(vec![], Duration::MAX).unwrap(),
    ] {
        assert!(timeline.clips().is_empty());
        assert_eq!(timeline.duration(MotionPreference::Full), Duration::ZERO);
    }
}

#[test]
fn stagger_duration_includes_an_earlier_clip_that_outlasts_the_last_clip() {
    let timeline = Timeline::stagger(
        vec![linear(ms(600), 1.0).into(), linear(ms(100), 1.0).into()],
        ms(200),
    )
    .unwrap();
    assert_eq!(timeline.duration(MotionPreference::Full), ms(600));
    let [first, second] = timeline.clips() else {
        panic!("expected two clips")
    };
    assert!(
        !first
            .sample(ms(300), MotionPreference::Full)
            .unwrap()
            .finished
    );
    assert!(
        second
            .sample(ms(300), MotionPreference::Full)
            .unwrap()
            .finished
    );
}

#[test]
fn zero_duration_sequence_clip_does_not_delay_its_successor() {
    let instant = Spring::new(0.0, 3.0, 1.0, 1.0, Duration::ZERO).unwrap();
    let timeline = Timeline::sequence(vec![instant.into(), linear(ms(90), 1.0).into()]).unwrap();
    let [first, second] = timeline.clips() else {
        panic!("expected two clips")
    };
    assert!(
        first
            .sample(ms(0), MotionPreference::Full)
            .unwrap()
            .finished
    );
    assert_eq!(second.start(), Duration::ZERO);
    assert_eq!(timeline.duration(MotionPreference::Full), ms(90));
}

#[test]
fn sequence_handoff_samples_both_clips_at_the_exact_boundary() {
    let timeline =
        Timeline::sequence(vec![linear(ms(40), 1.0).into(), linear(ms(60), 2.0).into()]).unwrap();
    let [first, second] = timeline.clips() else {
        panic!("expected two clips")
    };
    assert!(second.sample(ms(39), MotionPreference::Full).is_none());
    assert!(
        first
            .sample(ms(40), MotionPreference::Full)
            .unwrap()
            .finished
    );
    let start = second.sample(ms(40), MotionPreference::Full).unwrap();
    assert!(!start.finished);
    near(start.value, 0.0);
}

#[test]
fn zero_duration_reveal_exposes_the_final_frame_in_full_motion() {
    let sample = necrosis_motion::Reveal::new(Duration::ZERO)
        .unwrap()
        .sample(Duration::ZERO, MotionPreference::Full);
    near(sample.opacity, 1.0);
    near(sample.clip_right, 0.0);
    assert!(sample.finished);
}

#[test]
fn reveal_rejects_a_duration_that_collapses_the_interior_offset() {
    assert_eq!(
        necrosis_motion::Reveal::new(Duration::from_nanos(1)).unwrap_err(),
        MotionError::UnorderedKeyframes,
    );
}
