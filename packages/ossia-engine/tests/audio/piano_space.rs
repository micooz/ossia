use super::*;

#[test]
fn stereo_response_matches_the_modal_impulse_through_wraparound_and_decays() {
    let mut space = PianoSpace::new();
    for _ in 0..CAPACITY - 7 {
        assert_eq!(space.next(0.), [0., 0.]);
    }
    for n in 0..CAPACITY * 2 {
        let actual = space.next(if n == 0 { 1. } else { 0. });
        let mut expected = [0_f64; 2];
        if n < LENGTH {
            let t = n as f64 / RATE;
            for (frequency, decay, left, right) in [
                (97., 0.021, 0.092, 0.072),
                (173., 0.017, 0.056, 0.082),
                (317., 0.012, 0.066, 0.047),
            ] {
                let body = (TAU * frequency * t).sin() * (-t / decay).exp() * 2. / (decay * RATE);
                expected[0] += left * body;
                expected[1] += right * body;
            }
        }
        for (channel, side) in expected.iter_mut().zip(&space.reflections) {
            for &(delay, level) in side {
                if (delay..=delay + 2).contains(&n) {
                    *channel += f64::from(level) * [0.25, 0.5, 0.25][n - delay];
                }
            }
        }
        for (a, e) in actual.into_iter().zip(expected) {
            assert!((f64::from(a) - e).abs() < 1e-8, "frame {n}: {a} != {e}");
        }
    }
}
