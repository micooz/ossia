use super::{peaks, resize, Activations};

#[test]
fn interpolation_preserves_endpoints_and_channels() {
    let source = [0.0, 10.0, 2.0, 20.0, 4.0, 30.0];
    assert_eq!(
        resize(&source, 2, 5),
        [0.0, 10.0, 1.0, 15.0, 2.0, 20.0, 3.0, 25.0, 4.0, 30.0]
    );
    assert_eq!(resize(&source, 2, 2), [0.0, 10.0, 4.0, 30.0]);
}

#[test]
fn peak_detection_aligns_and_deduplicates_downbeats() {
    let mut normal = vec![[-1.0, -1.0]; 30];
    normal[4][0] = 1.0;
    normal[12][0] = 2.0;
    normal[20][0] = 1.0;
    normal[11][1] = 2.0;
    normal[15][1] = 1.0;
    let activations = Activations {
        frames: normal.len(),
        views: vec![normal.clone(), normal.clone(), normal.clone(), normal],
    };
    let result = peaks(&activations).unwrap();
    assert_eq!(result.beats, [0.08, 0.24, 0.4]);
    assert_eq!(result.downbeats, [0.24]);
}

#[test]
fn peak_detection_rejects_missing_or_nonfinite_normal_view() {
    let empty = Activations {
        frames: 10,
        views: vec![],
    };
    assert!(peaks(&empty).is_err());
    let mut view = vec![[0.0, 0.0]; 10];
    view[3][1] = f32::NAN;
    let invalid = Activations {
        frames: 10,
        views: vec![view; 4],
    };
    assert!(peaks(&invalid).is_err());
}
