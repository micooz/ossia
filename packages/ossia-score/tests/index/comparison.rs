use ossia_score::{build_index, compare_measures};
use ossia_types::{AnalysisStatus, DifferenceKind, MeasureDifference};

fn compare(a: &str, b: &str) -> Vec<MeasureDifference> {
    let score = |s: &str| {
        build_index(&format!(
            r"music = {{ {s} }} \score {{ \new Staff \music \layout {{}} }}"
        ))
    };
    let (status, diff) = compare_measures(&score(a), &score(b));
    assert_eq!(status, AnalysisStatus::Complete);
    diff
}

#[test]
fn notation() {
    for changed in [
        "d4 d e f",
        "c8 d8 e4 f2",
        "r4 d e f",
        "c4\\p d e f",
        "c4( d) e f",
        "<c e>4 d e f",
        "c4~ c d e",
        "c4-. d e f",
    ] {
        let d = compare("a1 | c4 d e f | g1 |", &format!("a1 | {changed} | g1 |"));
        assert_eq!(d.len(), 1, "{changed}");
        assert_eq!(d[0].left.start, 2);
        assert_eq!(d[0].left.end, 2);
    }
    assert!(compare("c4 d e f | g1 |", "c4 d4 e4 f4 | % note\n \\break g1 |").is_empty());
}
#[test]
fn insertion() {
    let d = compare("c1 | d1 | e1 |", "c1 | f1 | g1 | d1 | e1 |");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].kind, DifferenceKind::RightOnly);
    assert_eq!((d[0].right.start, d[0].right.end), (2, 3));
}

#[test]
fn piano_and_renamed_voices() {
    let piano = |name: &str, note: &str| {
        build_index(&format!(
            r#"upper = {{ c'1 | d'1 | }} {name} = {{ c1 | {note}1 | }} \score {{ \new PianoStaff << \new Staff \upper \new Staff \{name} >> \layout {{}} }}"#
        ))
    };
    let a = piano("lower", "d");
    assert!(compare_measures(&a, &piano("bass", "d")).1.is_empty());
    let (status, d) = compare_measures(&a, &piano("bass", "e"));
    assert_eq!(status, AnalysisStatus::Complete);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].staves, vec![1]);
    assert_eq!(d[0].left.start, 2);
}

#[test]
fn boundary_and_repeated_bars() {
    for (a, b, at) in [
        ("f1 | c1 |", "c1 |", 1),
        ("c1 | g1 |", "c1 |", 2),
        ("c1 | c1 | d1 | c1 |", "c1 | c1 | c1 |", 3),
    ] {
        let d = compare(a, b);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].kind, DifferenceKind::LeftOnly);
        assert_eq!(d[0].left.start, at);
    }
}
#[test]
fn relative_pitch_and_inherited_rhythm() {
    let relative = |s: &str| {
        build_index(&format!(
            r"melody = \relative c' {{ {s} }} \score {{ \new Staff \melody \layout {{}} }}"
        ))
    };
    let (status, d) = compare_measures(
        &relative("c4 d e f | g a b c |"),
        &relative("c4 d4 e4 f4 | g4 a4 b4 c4 |"),
    );
    assert_eq!(status, AnalysisStatus::Complete);
    assert!(d.is_empty());
    let (_, d) = compare_measures(
        &relative("c4 d e f | g a b c |"),
        &relative("c'4 d e f | g a b c |"),
    );
    assert_eq!(d[0].left.end, 2);
}

#[test]
fn cross_measure_marks_include_their_interior() {
    for marked in [
        r"c1( | d1 | e1) |",
        r"c1\< | d1 | e1\! |",
        r"c1\sustainOn | d1 | e1\sustainOff |",
    ] {
        let d = compare("c1 | d1 | e1 |", marked);
        assert_eq!(d.len(), 1, "{marked}");
        assert_eq!(d[0].left.end, 3);
    }
}

#[test]
fn printed_regions_match_a_changed_lower_staff_on_the_second_page() {
    use ossia_score::{build_layout, selection_geometry, SvgPage};
    let source = include_str!("../../../../tests/fixtures/rendered/polyphonic-pages/score.ly");
    let pages = [
        SvgPage {
            page: 1,
            svg: include_str!("../../../../tests/fixtures/rendered/polyphonic-pages/score-1.svg"),
        },
        SvgPage {
            page: 2,
            svg: include_str!("../../../../tests/fixtures/rendered/polyphonic-pages/score-2.svg"),
        },
    ];
    let index = build_index(source);
    let layout = build_layout(&index, &pages).unwrap();
    let geometry = selection_geometry(&index, &layout).unwrap();
    let edited = build_index(&source.replace(
        "Lower = \\relative c { c1 | % 1\n d1 | % 2\n e1",
        "Lower = \\relative c { c1 | % 1\n d1 | % 2\n f1",
    ));
    let (status, d) = compare_measures(&index, &edited);
    assert_eq!(status, AnalysisStatus::Complete);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].left.start, 3);
    assert_eq!(d[0].staves, vec![1]);
    assert!(geometry.pages[1]
        .regions
        .iter()
        .any(|r| r.locator.staff_index == 1 && r.locator.measure_start == 3));
    let reflow = build_index(&source.replace("\\pageBreak", ""));
    assert!(compare_measures(&index, &reflow).1.is_empty());
}

#[test]
fn compressed_rest_and_pickup() {
    let score = include_str!("../../../../tests/fixtures/rendered/compressed-rest/score.ly");
    let (status, d) = compare_measures(
        &build_index(score),
        &build_index(&score.replace("R1*4 | % 5", "R1*5 | % 6")),
    );
    assert_eq!(status, AnalysisStatus::Complete);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].kind, DifferenceKind::RightOnly);
    let d = compare(r"\partial 4 c4 | d1 |", r"\partial 4 e4 | d1 |");
    assert_eq!(d[0].left.end, 1);
}

#[test]
fn signature_marks_and_rhythm_are_visible() {
    for (a, b) in [
        (r"\key c \major c1 |", r"\key g \major c1 |"),
        (r"\time 4/4 c1 |", r"\time 2/2 c1 |"),
        (r"\clef bass c1 |", r"\clef treble c1 |"),
        (r"\tempo 4 = 80 c1 |", r"\tempo 4 = 90 c1 |"),
        (r"\tuplet 3/2 { c8 d e } f2. |", r"c8 d16 e16 f2. |"),
        ("cis1 |", "des1 |"),
        ("<c e>1 |", "<c g>1 |"),
        ("c2. d4 |", "c2 d2 |"),
        ("c1~ | c1 |", "c1 | c1 |"),
    ] {
        let d = compare(a, b);
        assert_eq!(d.len(), 1, "{a}");
        assert_eq!(d[0].kind, DifferenceKind::Modified);
    }
}
#[test]
fn large_repeated_score_has_a_local_edit() {
    let a = "c1 | d1 | ".repeat(1000);
    let d = compare(&a, &format!("{a} e1 |"));
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].right.start, 2001);
}

#[test]
fn forced_accidentals_are_visible_even_when_pitch_is_unchanged() {
    for (a, b) in [("c1 |", "c!1 |"), ("<c e>1 |", "<c e!>1 |")] {
        let changes = compare(a, b);
        assert_eq!(changes.len(), 1, "{b}");
        assert_eq!(changes[0].kind, DifferenceKind::Modified);
    }
}

#[test]
fn piano_with_tempo_track_and_inline_polyphony() {
    let source = r#"
upper = { c'1 | <d' f'>2 d'2 | << { e'1 } \\ { g2 a } >> | f'1 | }
lower = { c1 | <d f>1 | e1^\markup \italic "rit." | f1 | }
timing = { \set Score.tempoWholesPerMinute = #(/ 96 4) s1*4 }
\score { \new PianoStaff <<
  \new Staff << \upper \new NullVoice { \timing } >>
  \new Staff { \lower }
>> \layout {} }"#;
    let before = build_index(source);
    let after = build_index(
        &source
            .replace("<d' f'>", "<d'~ f'>")
            .replace("<d f>", "d")
            .replace("g2 a", "g2 b")
            .replace("f1 |", "a1 |"),
    );
    let (status, changes) = compare_measures(&before, &after);
    assert_eq!(status, AnalysisStatus::Complete);
    assert_eq!(
        changes
            .iter()
            .map(|d| (d.left.start, d.left.end, d.staves.clone()))
            .collect::<Vec<_>>(),
        [(2, 2, vec![0, 1]), (3, 3, vec![0]), (4, 4, vec![1])]
    );
    assert_eq!(before.measure_count(), Ok(4));
}

#[test]
fn inline_voices_inherit_written_durations_across_branch_boundaries() {
    let implicit = r"c4 << { f8 g } \\ { b a16 } >> e r8. |";
    let explicit = r"c4 << { f8 g8 } \\ { b8 a16 } >> e16 r8. |";
    assert!(compare(implicit, explicit).is_empty());
    for changed in [
        explicit.replace("b8 a16", "b16 a8"),
        explicit.replace("g8", "d8"),
    ] {
        assert_eq!(compare(implicit, &changed).len(), 1);
    }
    assert!(compare(
        r"c2 << { \tuplet 3/2 { d4 e f } } \\ { <g b> a } >> |",
        r"c2 << { \tuplet 3/2 { d4 e4 f4 } } \\ { <g b>4 a4 } >> |",
    )
    .is_empty());
}

#[test]
fn chord_ties_keep_their_member_position() {
    for (left, right) in [
        (
            r"<< { <c~ e>2 <c e>2 } \\ { g1 } >>",
            r"<< { <c e~>2 <c e>2 } \\ { g1 } >>",
        ),
        ("<c~ e g~>2 <c e g>2", "<c e~ g~>2 <c e g>2"),
        ("<c e~>2 <c e>2", "<c e>2~ <c e>2"),
    ] {
        let changes = compare(
            &format!("a1 | {left} | b1 |"),
            &format!("a1 | {right} | b1 |"),
        );
        assert_eq!(changes.len(), 1, "{left}");
        assert_eq!(changes[0].kind, DifferenceKind::Modified);
        assert_eq!((changes[0].left.start, changes[0].left.end), (2, 2));
    }
    assert!(compare("<c~ e>2 <c e>2 |", "<c ~ e>2 <c e> |").is_empty());
}

#[test]
fn implicit_parallel_branches_preserve_event_ownership() {
    let left = "c1 | << { c2 d2 } { e2 f2 } >> | g1 |";
    for right in [
        "c1 | << { c2 } { d2 e2 } { f2 } >> | g1 |",
        "c1 | << { c2 d2 } { e2 } { f2 } >> | g1 |",
    ] {
        let changes = compare(left, right);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].kind, DifferenceKind::Modified);
        assert_eq!((changes[0].left.start, changes[0].left.end), (2, 2));
    }
    assert!(compare(left, "c1 | << { c2 { d } } % voice\n { e2 f } >> | g1 |").is_empty());
    let standalone = compare(
        "<< { c1 | d1 | } { e1 | f1 | } >>",
        "<< { c1 | d1 | } { e1 | g1 | } >>",
    );
    assert_eq!(standalone[0].left.start, 2);
    let single = compare(
        "<< { c2 d2 } { e2 f2 } >> |",
        "<< { c2 } { d2 e2 } { f2 } >> |",
    );
    assert_eq!(single[0].left.start, 1);
}

#[test]
fn practice_anchors_skip_ambiguous_and_modified_material() {
    let index = |s: &str| {
        build_index(&format!(
            r"music = {{ {s} }} \score {{ \new Staff \music \layout {{}} }}"
        ))
    };
    let a = index("c1 | d1 | c1 | e1 |");
    let b = index("g1 | c1 | d1 | c1 | a1 |");
    assert_eq!(
        ossia_score::matching_measures(&a, &b),
        [(2, 3)].into_iter().collect()
    );
    assert_eq!(ossia_score::matching_measures(&a, &a).len(), 4);
}
