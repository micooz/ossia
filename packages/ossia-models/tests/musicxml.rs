use super::*;

#[test]
fn score_validation_rejects_incomplete_or_wrong_documents() {
    assert!(validate_score(
        b"<score-partwise><part><measure><note/></measure></part></score-partwise>"
    )
    .is_ok());
    for invalid in [
        &b"<other><part><measure><note/></measure></part></other>"[..],
        &b"<score-partwise><part><measure/></part></score-partwise>"[..],
        &b"<score-partwise><part><measure><note/></measure></part>"[..],
        &b"<score-partwise><other><part><measure><note/></measure></part></other></score-partwise>"
            [..],
        &b"<score-partwise><part><measure><note/></measure></part></score-partwise><extra/>"[..],
    ] {
        assert!(
            validate_score(invalid).is_err(),
            "{}",
            String::from_utf8_lossy(invalid)
        );
    }
}
