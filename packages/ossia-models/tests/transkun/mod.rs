use super::decode::*;
use super::midi;
use midly::{MidiMessage, Smf, TrackEventKind};

#[test]
fn viterbi_backward_decodes_intervals_singletons_and_forced_start() {
    // 2 tracks, T=6 frames.
    // Track 0: interval (1, 3) with score +5.0, interval (3, 5) with score +4.0, singleton (0, 0) +1.5.
    // Track 1: negative everywhere except (2, 4) with score +3.0 and diagonal (5, 5) +2.0.
    let t = 6usize;
    let n_sym = 2usize;
    let mut s = vec![-1.0f32; t * t * n_sym];
    let set = |s: &mut [f32], e: usize, b: usize, k: usize, val: f32| {
        s[(e * t + b) * n_sym + k] = val;
    };
    set(&mut s, 0, 0, 0, 1.5);
    set(&mut s, 3, 1, 0, 5.0);
    set(&mut s, 5, 3, 0, 4.0);
    set(&mut s, 4, 2, 1, 3.0);
    set(&mut s, 5, 5, 1, 2.0);

    let full = viterbi_backward(&s, t, n_sym, None);
    assert_eq!(full[0], vec![(0, 0), (1, 3), (3, 5)]);
    assert_eq!(full[1], vec![(2, 4), (5, 5)]);

    // With forcedStartPos = [3, 4], skip earlier intervals.
    let forced = viterbi_backward(&s, t, n_sym, Some(&[3, 4]));
    assert_eq!(forced[0], vec![(3, 5)]);
    assert_eq!(forced[1], vec![(5, 5)]);
}

#[test]
fn continuous_bernoulli_mean_is_smooth_and_monotone() {
    assert!((continuous_bernoulli_mean(0.0) - 0.5).abs() < 1e-12);
    assert!((continuous_bernoulli_mean(1e-4) - (0.5 + 1e-4 / 12.0)).abs() < 1e-12);
    // At logit=2.0, p = 1/(1+e^-2), exact mean = p/(2p-1) - 1/2 ~= 0.65651764.
    assert!((continuous_bernoulli_mean(2.0) - 0.65651764).abs() < 1e-6);
    assert!((continuous_bernoulli_mean(-2.0) - (1.0 - 0.65651764)).abs() < 1e-6);
    assert!((refine_offset(0.0)).abs() < 1e-12);
    assert!(refine_offset(20.0) <= 0.5 && refine_offset(-20.0) >= -0.5);
}

#[test]
fn stitch_merges_incomplete_boundary_notes_and_trims_overlaps() {
    let seg1 = vec![
        Note {
            start: 1.0,
            end: 8.0,
            pitch: 60,
            velocity: 80,
            has_onset: true,
            has_offset: false,
        },
        Note {
            start: 2.0,
            end: 3.5,
            pitch: 64,
            velocity: 75,
            has_onset: true,
            has_offset: true,
        },
    ];
    let seg2 = vec![
        Note {
            start: 7.5,
            end: 10.2,
            pitch: 60,
            velocity: 80,
            has_onset: false,
            has_offset: true,
        },
        Note {
            start: 3.0,
            end: 4.5,
            pitch: 64,
            velocity: 70,
            has_onset: true,
            has_offset: true,
        },
    ];
    let merged = stitch_and_resolve(vec![seg1, seg2], 12.0);
    // Pitch 60 merged from 1.0 to 10.2; pitch 64 replaced/trimmed cleanly.
    let c4: Vec<_> = merged.iter().filter(|n| n.pitch == 60).collect();
    assert_eq!(c4.len(), 1);
    assert!((c4[0].start - 1.0).abs() < 1e-9);
    assert!((c4[0].end - 10.2).abs() < 1e-9);
}

#[test]
fn midi_encode_emits_balanced_notes_and_pedals() {
    let notes = vec![
        Note {
            start: 0.25,
            end: 1.0,
            pitch: 60,
            velocity: 90,
            has_onset: true,
            has_offset: true,
        },
        Note {
            start: 0.2,
            end: 1.1,
            pitch: -64,
            velocity: 127,
            has_onset: true,
            has_offset: true,
        },
    ];
    let bytes = midi::encode(&notes);
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!(smf.tracks.len(), 1);
    let mut note_ons = 0;
    let mut note_offs = 0;
    let mut ccs = 0;
    for ev in &smf.tracks[0] {
        if let TrackEventKind::Midi { message, .. } = ev.kind {
            match message {
                MidiMessage::NoteOn { vel, .. } if vel.as_int() > 0 => note_ons += 1,
                MidiMessage::NoteOff { .. } | MidiMessage::NoteOn { .. } => note_offs += 1,
                MidiMessage::Controller { controller, .. } if controller.as_int() == 64 => {
                    ccs += 1
                }
                _ => {}
            }
        }
    }
    assert_eq!(note_ons, 1);
    assert_eq!(note_offs, 1);
    assert_eq!(ccs, 2);
}

#[test]
#[ignore = "requires OSSIA_TEST_TRANSKUN_MODEL and OSSIA_TEST_TRANSKUN_REF"]
fn frontend_and_viterbi_match_pytorch_reference_fixtures() {
    let model_dir = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_TRANSKUN_MODEL").unwrap());
    let ref_dir = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_TRANSKUN_REF").unwrap());
    let read_f32 = |path: std::path::PathBuf| -> Vec<f32> {
        std::fs::read(path)
            .unwrap()
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    };

    let frontend = super::features::MelFrontend::load(&model_dir).unwrap();
    let audio = read_f32(ref_dir.join("ref3b_audio.f32"));
    let expected_feat = read_f32(ref_dir.join("ref3b_features.f32"));
    let (actual_feat, frames) = frontend.extract(&audio);
    assert_eq!(frames, 66);
    assert_eq!(actual_feat.len(), expected_feat.len());
    let max_err = actual_feat
        .iter()
        .zip(expected_feat.iter())
        .map(|(&a, &b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    eprintln!("MelFrontend max_abs_err vs PyTorch = {max_err:.3e}");
    assert!(max_err < 1e-4, "MelFrontend max_abs_err too large: {max_err}");

    let s = read_f32(ref_dir.join("ref3c_S.f32"));
    let expected_map: std::collections::HashMap<String, Vec<[usize; 2]>> =
        serde_json::from_str(&std::fs::read_to_string(ref_dir.join("ref3c_intervals.json")).unwrap())
            .unwrap();
    let decoded = viterbi_backward(&s, 66, 90, None);
    for (k, intervals) in decoded.iter().enumerate() {
        let exp: Vec<(usize, usize)> = expected_map[&k.to_string()]
            .iter()
            .map(|pair| (pair[0], pair[1]))
            .collect();
        assert_eq!(intervals, &exp, "track {k} mismatch");
    }
}
