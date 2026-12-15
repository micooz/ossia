use super::NotationGrid;

#[test]
fn inferred_tempo_rounding_stays_close_to_every_pulse() {
    for (unit, period) in [(1.0, 0.503), (1.5, 0.88), (1.0, 0.219)] {
        let seconds: Vec<_> = (0..=400).map(|i| 1.25 + f64::from(i) * period).collect();
        let quarters = (0..=400).map(|i| f64::from(i) * unit).collect();
        let grid = NotationGrid::new(seconds, quarters).unwrap();
        let playback = grid.inferred_playback().unwrap();
        let tempos = playback.tempos;
        assert_eq!(playback.lead_in_ms, 1250);
        let mut elapsed = 0.0;
        for i in 0..400 {
            let tick = (f64::from(i) * unit * 480.0) as u64;
            let bpm = tempos[tempos.partition_point(|t| t.0 <= tick) - 1]
                .1
                .round();
            elapsed += 60.0 * unit / bpm;
            assert!((elapsed - f64::from(i + 1) * period).abs() < 0.006);
        }
    }
}

#[test]
fn lead_in_preserves_pickup_and_ignores_small_or_negative_origins() {
    for (origin, delay) in [(-0.2, 0), (0.0, 0), (0.03, 0), (0.031, 31), (1.25, 1250)] {
        let grid = NotationGrid::new(
            vec![origin, origin + 0.25, origin + 0.75, origin + 1.75],
            vec![0.0, 0.5, 1.5, 2.5],
        )
        .unwrap();
        let playback = grid.inferred_playback().unwrap();
        assert_eq!(playback.lead_in_ms, delay);
        assert_eq!(playback.tempos, [(0, 120.0), (720, 60.0)]);
        assert!(grid.anchored_at(2.0).unwrap().inferred_playback().is_err());
    }
}

#[test]
fn tempo_correction_is_bounded_across_changes() {
    let grid = NotationGrid::new(vec![0.0, 1.49, 1.72, 2.25], vec![0.0, 1.0, 2.0, 3.0]).unwrap();
    let playback = grid.inferred_playback().unwrap();
    for ((tick, bpm), (i, duration)) in playback
        .tempos
        .iter()
        .zip([1.49, 0.23, 0.53].into_iter().enumerate())
    {
        assert_eq!(*tick, 480 * i as u64);
        assert_eq!(bpm.fract(), 0.0);
        assert!((bpm - 60.0 / duration).abs() < 1.0);
    }
    let invalid = NotationGrid::new(vec![0.0, 1e6], vec![0.0, 1.0]).unwrap();
    assert!(invalid.inferred_playback().is_err());
}
