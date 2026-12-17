use super::*;

#[test]
fn jumps_restore_controls_and_keep_track_identity_and_same_tick_order() {
    let track = [
        (0, Kind::Meta(3, b"solo".to_vec())),
        (0, Kind::Meta(0x51, vec![7, 161, 32])),
        (0, Kind::Channel(0xc2, 40, None)),
        (12, Kind::SysEx(0xf0, vec![1, 2, 0xf7])),
        (12, Kind::Channel(0x92, 64, Some(87))),
        (12, Kind::Channel(0xc2, 45, None)),
        (15, Kind::Meta(0x51, vec![3, 208, 144])),
        (18, Kind::Channel(0xb2, 64, Some(127))),
        (22, Kind::Channel(0x82, 64, Some(35))),
        (24, Kind::Channel(0xb2, 64, Some(0))),
    ]
    .into_iter()
    .enumerate()
    .map(|(serial, (tick, kind))| SliceEvent {
        tick,
        serial,
        priority: 0,
        kind,
    })
    .collect();
    let input = write_midi(1, 96, 30, &[vec![], track]).unwrap();
    let output = repeat_runs(&input, &[0..20, 12..30]).unwrap();
    let raw = parse_raw(&output).unwrap();
    assert_eq!(
        (raw.format, raw.division, raw.last_tick, raw.tracks.len()),
        (1, 96, 38, 2)
    );
    let events = &raw.tracks[1];
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e.kind, Kind::Meta(3, _)))
            .count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e.kind, Kind::SysEx(..)))
            .count(),
        2
    );
    let midi = crate::parse_midi(&output).unwrap();
    assert_eq!(
        midi.tracks[1]
            .notes
            .iter()
            .map(|n| (n.time, n.duration, n.channel, n.velocity))
            .collect::<Vec<_>>(),
        [(12, Some(8), 2, 87), (20, Some(10), 2, 87)]
    );
    assert_eq!(
        midi.tempos
            .iter()
            .map(|t| (t.tick, t.microseconds_per_quarter))
            .collect::<Vec<_>>(),
        [(0, 500000), (15, 250000), (20, 500000), (23, 250000)]
    );
    assert_eq!(
        midi.sustain
            .iter()
            .map(|p| (p.time, p.down))
            .collect::<Vec<_>>(),
        [(18, true), (20, false), (26, true), (32, false)]
    );
    assert_eq!(
        midi.tracks[1]
            .programs
            .iter()
            .map(|p| (p.time, p.program))
            .collect::<Vec<_>>(),
        [(0, 40), (12, 45), (20, 40), (20, 45)]
    );
}

#[test]
fn jump_keeps_release_velocity_and_resets_program_before_the_first_attack() {
    let events = [
        (0, Kind::Channel(0x90, 60, Some(95))),
        (0, Kind::Channel(0xc0, 40, None)),
        (12, Kind::Channel(0x80, 60, Some(63))),
        (12, Kind::Channel(0x90, 62, Some(100))),
        (24, Kind::Channel(0x80, 62, Some(8))),
    ]
    .into_iter()
    .enumerate()
    .map(|(serial, (tick, kind))| RawEvent { tick, serial, kind })
    .collect::<Vec<_>>();
    let result = splice(&events, &[0..12, 0..24], 24);
    let boundary = result
        .iter()
        .filter(|event| event.tick == 12)
        .filter_map(|event| match event.kind {
            Kind::Channel(s, k, v) => Some((s, k, v)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        boundary,
        [
            (0x80, 60, Some(63)),
            (0xc0, 0, None),
            (0x90, 60, Some(95)),
            (0xc0, 40, None)
        ]
    );
}
