use super::lead_in::restore;
use midly::{
    Format, Header,
    MetaMessage::{EndOfTrack, Marker, Tempo},
    Smf, Timing, TrackEvent,
    TrackEventKind::Meta,
};

const LEAD: &str = r"\new Devnull { \grace { s4*500/225 } s1 }";

fn conductor(second: u32) -> Vec<u8> {
    let mut file = Smf::new(Header::new(Format::Parallel, Timing::Metrical(480.into())));
    file.tracks.push(vec![
        TrackEvent {
            delta: 0.into(),
            kind: Meta(Tempo(600_000.into())),
        },
        TrackEvent {
            delta: 120.into(),
            kind: Meta(Marker(b"cue")),
        },
        TrackEvent {
            delta: (second - 120).into(),
            kind: Meta(Marker(b"change")),
        },
        TrackEvent {
            delta: 0.into(),
            kind: Meta(Tempo(750_000.into())),
        },
        TrackEvent {
            delta: 480.into(),
            kind: Meta(EndOfTrack),
        },
    ]);
    let mut bytes = vec![];
    file.write_std(&mut bytes).unwrap();
    bytes
}

#[test]
fn restores_at_boundary_without_shifting_markers_or_later_tempos() {
    let mut bytes = conductor(480);
    restore(&mut bytes, LEAD).unwrap();
    let file = Smf::parse(&bytes).unwrap();
    let t = &file.tracks[0];
    assert_eq!(
        t.iter().map(|e| e.delta.as_int()).collect::<Vec<_>>(),
        [0, 120, 120, 240, 0, 480]
    );
    assert_eq!(t[0].kind, Meta(Tempo(1_000_000.into())));
    assert_eq!(t[1].kind, Meta(Marker(b"cue")));
    assert_eq!(t[2].kind, Meta(Tempo(600_000.into())));
    assert_eq!(t[3].kind, Meta(Marker(b"change")));
    assert_eq!(t[4].kind, Meta(Tempo(750_000.into())));
    let once = bytes.clone();
    restore(&mut bytes, LEAD).unwrap();
    assert_eq!(bytes, once);
}

#[test]
fn explicit_tempo_at_the_first_beat_wins() {
    let mut bytes = conductor(240);
    restore(&mut bytes, LEAD).unwrap();
    let file = Smf::parse(&bytes).unwrap();
    let t = &file.tracks[0];
    assert_eq!(t.len(), 5);
    assert_eq!(t[0].kind, Meta(Tempo(1_000_000.into())));
    assert_eq!(t[3].kind, Meta(Tempo(750_000.into())));
}

#[test]
fn unrelated_graces_and_explicit_changes_inside_lead_are_preserved() {
    for (source, tick) in [
        (r"\new Staff { \grace { s4*500/225 } s1 }", 480),
        (r"% \new Devnull { \grace { s4*500/225 } s1 }", 480),
        (LEAD, 180),
    ] {
        let mut bytes = conductor(tick);
        let original = bytes.clone();
        restore(&mut bytes, source).unwrap();
        assert_eq!(bytes, original);
    }
}
