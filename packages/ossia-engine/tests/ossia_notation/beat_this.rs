use super::decode_output;

fn worker_output() -> ossia_types::BeatThisOutput {
    ossia_types::BeatThisOutput {
        activations: ossia_types::BeatThisActivations {
            frames: 2,
            views: vec![vec![[0.25, -0.5]; 2]; ossia_types::BEAT_THIS_SCALES.len()],
        },
        beats: vec![0.02],
        downbeats: vec![0.02],
    }
}

#[test]
fn beat_worker_output_uses_shared_wire_contract() {
    let output = worker_output();
    let bytes = serde_json::to_vec(&output).unwrap();
    let decoded = decode_output(&bytes).unwrap();
    assert_eq!(
        decoded.activations.views.len(),
        ossia_types::BEAT_THIS_SCALES.len()
    );
    assert_eq!(
        decoded.activations.views[ossia_types::BEAT_THIS_NORMAL_VIEW][1],
        [0.25, -0.5]
    );
    assert_eq!(decoded.beats, [0.02]);
    assert_eq!(decoded.downbeats, [0.02]);
    assert_eq!(
        ossia_types::BEAT_THIS_SCALES[ossia_types::BEAT_THIS_NORMAL_VIEW],
        1.0
    );
}

#[test]
fn rejects_inconsistent_activation_dimensions() {
    let mut missing_view = worker_output();
    missing_view.activations.views.pop();
    let mut short_view = worker_output();
    short_view.activations.views[0].pop();
    let mut single_frame = worker_output();
    single_frame.activations.frames = 1;
    for view in &mut single_frame.activations.views {
        view.truncate(1);
    }
    for output in [missing_view, short_view, single_frame] {
        let bytes = serde_json::to_vec(&output).unwrap();
        let error = decode_output(&bytes).unwrap_err();
        assert_eq!(error.message, "invalid Beat This! activation dimensions");
    }
}
