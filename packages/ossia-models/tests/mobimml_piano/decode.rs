use super::*;

#[test]
fn decodes_notes_and_pedals_and_clips_end() {
    let n = 100;
    let mut output = vec![vec![0.; n * 88]; 4];
    output.extend([vec![0.; n], vec![0.; n], vec![0.; n]]);
    for (i, value) in [(19, 0.4), (20, 0.9), (21, 0.5)] {
        output[0][i * 88 + 39] = value;
    }
    for i in 20..70 {
        output[2][i * 88 + 39] = 0.9;
    }
    output[3][20 * 88 + 39] = 0.75;
    for (i, value) in [(59, 0.4), (60, 0.9), (61, 0.5)] {
        output[1][i * 88 + 39] = value;
    }
    output[6][30..80].fill(0.8);
    for (i, value) in [(74, 0.4), (75, 0.9), (76, 0.5)] {
        output[5][i] = value;
    }
    let events = decode(&output, 0.65).unwrap();
    assert_eq!(events.notes.len(), 1);
    assert_eq!(events.notes[0].pitch, 60);
    assert_eq!(events.notes[0].velocity, 96);
    assert!(events.notes[0].end <= 0.65);
    assert_eq!(events.pedals.len(), 1);
    assert_eq!(events.pedals[0].1, 0.65);
}

#[test]
fn silent_input_and_bad_shapes() {
    let output = vec![
        vec![0.; 10 * 88],
        vec![0.; 10 * 88],
        vec![0.; 10 * 88],
        vec![0.; 10 * 88],
        vec![0.; 10],
        vec![0.; 10],
        vec![0.; 10],
    ];
    let events = decode(&output, 0.1).unwrap();
    assert!(events.notes.is_empty() && events.pedals.is_empty());
    assert!(decode(&output[..6], 0.1).is_err());
}
