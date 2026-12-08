use super::*;

fn sample() -> DuetPerformance {
    DuetPerformance {
        notes: vec![
            DuetNote {
                pitch: 60,
                velocity: 127,
                start_seconds: 0.1,
                end_seconds: 0.5,
            },
            DuetNote {
                pitch: 60,
                velocity: 64,
                start_seconds: 0.8,
                end_seconds: 1.0,
            },
        ],
        pedal: vec![
            DuetPedal {
                seconds: 0.3,
                value: 127,
                channel: 0,
            },
            DuetPedal {
                seconds: 1.2,
                value: 0,
                channel: 0,
            },
        ],
    }
}

#[test]
fn sustain_is_cut_by_repeated_pitch_and_invalid_frames_are_zero() {
    let window = duet_window(&sample(), 0.0).unwrap();
    let frame = window.frames;
    let pitch = 60 - 21;
    assert_eq!(window.roll[pitch * frame + 5], 1.0);
    assert_eq!(window.roll[pitch * frame + 25], 0.0);
    assert_eq!(window.roll[(PITCHES + pitch) * frame + 39], 1.0);
    assert_eq!(window.roll[(PITCHES + pitch) * frame + 50], 1.0);
    assert_eq!(window.roll[(2 * PITCHES + pitch) * frame + 5], 1.0);
    assert_eq!(window.roll[(3 * PITCHES + pitch) * frame + 5], 1.0);
    assert_eq!(window.roll[(4 * PITCHES) * frame + 20], 1.0);
    assert!(!window.frame_valid[60]);
    assert_eq!(window.roll[(4 * PITCHES + 1) * frame + 60], 0.0);
}

#[test]
fn context_and_invalid_input_are_handled() {
    let mut performance = sample();
    performance.notes[0].start_seconds = 31.0;
    performance.notes[0].end_seconds = 31.5;
    performance.notes[1].start_seconds = 32.0;
    performance.notes[1].end_seconds = 33.0;
    let window = duet_window(&performance, 32.0).unwrap();
    assert_eq!(window.note_ids, [0, 1]);
    assert_eq!(window.note_context, [true, false]);
    assert_eq!(window.note_times, [7.0, 8.0]);
    performance.pedal[0].channel = 16;
    assert!(duet_window(&performance, 32.0).is_err());
}
