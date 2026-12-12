use super::*;

#[test]
fn invalid_xml_and_unsupported_roots_report_read_errors() {
    for xml in ["<score-partwise>", "<score-timewise/>"] {
        let error = convert(xml, Options::default()).unwrap_err();
        let Error::Read(message) = &error else {
            panic!("expected a read error for {xml}")
        };
        assert!(!message.is_empty());
        assert_eq!(error.to_string(), *message);
    }
}

#[test]
fn a_pitch_without_an_octave_reports_a_write_error() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
        <part id="P1"><measure number="1">
            <attributes><divisions>1</divisions></attributes>
            <note><pitch><step>C</step></pitch><duration>1</duration><type>quarter</type></note>
        </measure></part>
    </score-partwise>"#;
    let error = convert(xml, Options::default()).unwrap_err();
    let Error::Write(message) = &error else {
        panic!("expected a write error")
    };
    assert!(message.contains("octave"));
    assert_eq!(error.to_string(), *message);
}

fn convert_part(measures: &str) -> String {
    let xml = format!(
        r#"<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1">{measures}</part></score-partwise>"#
    );
    convert(&xml, Options::default())
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn instrument_change_resets_concert_pitch_without_rewriting_notes() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions>
        <transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>
        <measure><attributes><transpose><chromatic>0</chromatic></transpose></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    let (before, after) = text.split_once("%{ end measure").unwrap();
    assert!(
        before.contains(r"\transposition bes") && before.contains("d' 4"),
        "{text}"
    );
    assert!(
        after.contains(r"\transposition c'") && after.contains("d' 4"),
        "{text}"
    );
}

#[test]
fn unpitched_strokes_and_mixed_chords_keep_their_positions_and_gaps() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><unpitched><display-step>F</display-step><display-octave>5</display-octave></unpitched><duration>1</duration></note>
        <note><unpitched><display-step>A</display-step><display-octave>4</display-octave></unpitched><duration>2</duration></note>
        <note><chord/><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    assert!(text.contains("f'' 4 < a' c'' > 2 d' 4"), "{text}");
}

#[test]
fn nested_triplets_factor_the_combined_ratio_and_close_both_levels() {
    let mut xml = String::from("<measure><attributes><divisions>9</divisions></attributes>");
    for (actual, normal, marks) in [
        (3, 2, r#"<tuplet type="start" number="1"/>"#),
        (3, 2, ""),
        (
            9,
            4,
            r#"<tuplet type="start" number="2"><tuplet-actual><tuplet-number>3</tuplet-number></tuplet-actual></tuplet>"#,
        ),
        (9, 4, ""),
        (
            9,
            4,
            r#"<tuplet type="stop" number="2"/><tuplet type="stop" number="1"/>"#,
        ),
    ] {
        let (length, kind) = if actual == 3 {
            (6, "quarter")
        } else {
            (2, "eighth")
        };
        xml.push_str(&format!("<note><rest/><duration>{length}</duration><type>{kind}</type>
            <time-modification><actual-notes>{actual}</actual-notes><normal-notes>{normal}</normal-notes></time-modification>
            <notations>{marks}</notations></note>"));
    }
    xml.push_str("<note><rest/><duration>9</duration><type>quarter</type></note></measure>");
    let text = convert_part(&xml);
    assert!(
        text.contains(r"\tuplet 3/2 { r 4 r 4 \tuplet 3/2 { r 8 r 8 r 8 } } r 4"),
        "{text}"
    );
}

#[test]
fn grace_groups_follow_their_own_anchor_and_stop_at_a_before_grace() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
      <note><grace steal-time-previous="20"/><pitch><step>D</step><octave>4</octave></pitch><type>16th</type></note>
      <note><grace slash="no" steal-time-following="20"/><pitch><step>E</step><octave>4</octave></pitch><type>16th</type></note>
      <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note>
      <note><grace/><pitch><step>G</step><octave>4</octave></pitch><type>eighth</type></note>
      <note><grace/><pitch><step>A</step><octave>4</octave></pitch><type>eighth</type></note>
      </measure>"#,
    );
    assert!(
        text.contains(
            r"\afterGrace { c' 4 } { d' 16 } \grace { e' 16 } \afterGrace { f' 4 } { g' 8 a' 8 }"
        ),
        "{text}"
    );
}

#[test]
fn a_word_ending_only_draws_an_extender_when_requested() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><syllabic>end</syllabic><text>sic</text></lyric></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><lyric><text>ah</text><extend type="start"/></lyric></note>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><lyric><extend type="stop"/></lyric></note>
        </measure>"#,
    );
    assert!(text.contains(r#""sic" "ah" __"#), "{text}");
}

#[test]
fn words_and_rehearsal_marks_are_escaped_and_keep_their_offset() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><rehearsal>A</rehearsal></direction-type></direction>
        <note><rest/><duration>1</duration></note>
        <direction placement="below"><direction-type><words>Say "Hi" \fine</words></direction-type></direction>
        <note><rest/><duration>1</duration></note></measure>"#,
    );
    assert!(
        text.contains(r#"\mark \markup "A" s1*65536/262144 <>_\markup "Say \"Hi\" \\fine""#),
        "{text}"
    );
}

#[test]
fn note_and_chord_marks_preserve_their_written_techniques() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><articulations><accent/><tenuto/></articulations><ornaments><trill-mark/></ornaments></notations></note>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration>
        <notations><technical><up-bow/></technical><ornaments><turn/></ornaments></notations></note>
      <note><chord/><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note>
      <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration>
        <notations><ornaments><tremolo type="single">3</tremolo></ornaments></notations></note>
      </measure>"#,
    );
    for mark in [
        r"\accent", r"\tenuto", r"\trill", r"\upbow", r"\turn", ":32",
    ] {
        assert_eq!(text.matches(mark).count(), 1, "{text}");
    }
}

#[test]
fn figured_bass_has_an_independent_rhythm_and_validated_symbols() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
       <figured-bass><figure><figure-number>6</figure-number></figure><duration>1</duration></figured-bass>
       <note><rest/><duration>2</duration></note>
       <figured-bass parentheses="yes"><figure><prefix>sharp</prefix><figure-number>4</figure-number></figure></figured-bass>
       <note><rest/><duration>1</duration></note></measure>"#,
    );
    assert!(
        text.contains(
            r"\new FiguredBass \figuremode { <6>1*65536/262144 s1*65536/262144 <[4+]>1*65536/262144"
        ),
        "{text}"
    );
}

#[test]
fn transposition_tracks_the_staff_and_the_exact_beat() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions><staves>2</staves>
      <transpose number="1"><chromatic>-2</chromatic></transpose>
      <transpose number="2"><chromatic>0</chromatic><octave-change>-1</octave-change></transpose></attributes>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
      <attributes><transpose number="1"><chromatic>0</chromatic></transpose></attributes>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
      <backup><duration>2</duration></backup>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><staff>2</staff></note></measure>"#,
    );
    let staves: Vec<_> = text.split(r"\new Staff ").skip(1).collect();
    assert_eq!(staves.len(), 2, "{text}");
    assert!(
        staves[0].contains(r"\transposition bes s1*65536/262144 \transposition c'"),
        "{text}"
    );
    assert!(
        staves[1].contains(r"\transposition c ")
            && staves[1].matches(r"\transposition").count() == 1,
        "{text}"
    );
}

#[test]
fn a_dynamic_before_a_grace_is_not_moved_to_the_main_beat() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><dynamics><f/></dynamics></direction-type></direction>
        <note><grace slash="no"/><pitch><step>D</step><octave>4</octave></pitch><type>eighth</type></note>
        <direction><direction-type><dynamics><p/></dynamics></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    assert!(
        text.contains(r"\grace { d' 8 \f }") && text.contains(r"<>\p"),
        "{text}"
    );
    assert!(!text.contains(r"<>\f"), "{text}");
}

#[test]
fn hidden_lyric_anchors_get_a_timed_line_without_a_playback_note() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note print-object="no" print-lyric="yes"><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><lyric><text>here</text></lyric></note>
        <note print-object="no"><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice></note></measure>"#,
    );
    assert!(
        text.contains(r#"\new Lyrics \lyricmode { "here"1*65536/262144"#),
        "{text}"
    );
    assert!(
        !text.contains("d' 4") && !text.contains(r"\addlyrics"),
        "{text}"
    );
}

#[test]
fn reports_specific_losses_once_per_measure_without_changing_the_source() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Drums</part-name>
          <midi-instrument id="I1"><midi-unpitched>23</midi-unpitched></midi-instrument>
        </score-part></part-list><part id="P1"><measure number="7a">
          <attributes><divisions>1</divisions></attributes>
          <note><unpitched/><duration>1</duration><notations><ornaments><turn/></ornaments></notations></note>
          <note><unpitched/><duration>1</duration></note>
        </measure><measure number="8"><note><unpitched/><duration>1</duration></note></measure></part>
        </score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.source, convert(xml, Options::default()).unwrap());
    let positions: Vec<_> = report
        .diagnostics
        .iter()
        .map(|item| (item.part.as_str(), item.measure.as_deref(), item.feature))
        .collect();
    assert_eq!(
        positions,
        [
            ("P1", None, "midi-unpitched"),
            ("P1", Some("7a"), "unpitched"),
            ("P1", Some("8"), "unpitched")
        ]
    );
    assert!(report.diagnostics[1].to_string().contains("7a"));
}

#[test]
fn a_simple_part_has_no_loss_diagnostics() {
    let xml = r#"<score-partwise><part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><articulations><tenuto/></articulations><ornaments><trill-mark/></ornaments></notations>
        </note></measure></part></score-partwise>"#;
    assert!(
        convert_with_diagnostics(xml, Options::default())
            .unwrap()
            .diagnostics
            .is_empty()
    );
}

#[test]
fn grace_chords_keep_per_pitch_fingerings_in_the_original_note_order() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
      <note><grace slash="no"/><pitch><step>G</step><octave>4</octave></pitch><type>eighth</type>
          <notations><technical><fingering>5</fingering></technical></notations></note>
      <note><grace slash="no"/><chord/><pitch><step>C</step><octave>4</octave></pitch><type>eighth</type>
          <notations><technical><fingering>1</fingering></technical></notations></note>
      <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    assert!(
        text.contains(r"\grace { < g' -5 c' -1 > 8 } e' 4"),
        "{text}"
    );
}

#[test]
fn percussion_and_pitched_chords_keep_sung_syllables() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
      <note><unpitched/><duration>1</duration><lyric><text>tap</text></lyric></note>
      <note><unpitched/><duration>1</duration><lyric><text>boom</text></lyric></note>
      <note><chord/><unpitched/><duration>1</duration></note>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><text>sing</text></lyric></note>
      <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note>
      </measure>"#,
    );
    assert!(text.contains(r#""tap" "boom" "sing""#), "{text}");
}

#[test]
fn rehearsal_labels_and_navigation_symbols_can_coincide() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
      <direction><direction-type><rehearsal>A</rehearsal><rehearsal>bis</rehearsal></direction-type></direction>
      <direction><direction-type><words>dolce</words></direction-type></direction>
      <direction><direction-type><segno/></direction-type></direction>
      <note><rest/><duration>1</duration></note>
      <direction><direction-type><coda/></direction-type></direction>
      <direction><direction-type><words>D.S. al fine</words></direction-type></direction>
      <note><rest/><duration>1</duration></note></measure>"#,
    );
    for item in [
        r#"\mark \markup "A""#,
        r#"<>^\markup "bis""#,
        r#"<>^\markup "dolce""#,
        r#"\musicglyph "scripts.segno""#,
        r#"\musicglyph "scripts.coda""#,
        r#""D.S. al fine""#,
    ] {
        assert!(text.contains(item), "{item}: {text}");
    }
    assert_eq!(text.matches(r"\mark ").count(), 1);
}

#[test]
fn ornaments_and_playing_techniques_map_to_distinct_commands() {
    for (tag, expected) in [
        ("inverted-turn", r"\reverseturn"),
        ("mordent", r"\mordent"),
        ("inverted-mordent", r"\prall"),
        ("shake", r"\prallprall"),
        ("schleifer", r#"\musicglyph "scripts.bachschleifer""#),
    ] {
        let text = convert_part(&format!(
            r#"<measure><attributes><divisions>1</divisions></attributes>
          <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
          <notations><ornaments><{tag}/></ornaments></notations></note></measure>"#
        ));
        assert!(text.contains(expected), "{tag}: {text}");
    }
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><articulations><strong-accent/><detached-legato/><breath-mark/><caesura/><scoop/></articulations>
        <technical><down-bow/><open-string/><thumb-position/><stopped/><snap-pizzicato/><fingering>2</fingering>
        <string>4</string><fingering>abc</fingering></technical></notations></note></measure>"#,
    );
    for mark in [
        r"\marcato",
        r"\portato",
        r"\breathe",
        r"\caesura",
        r"\downbow",
        r"\open",
        r"\thumb",
        r"\stopped",
        r"\snappizzicato",
        "-2",
        r"\4",
    ] {
        assert!(text.contains(mark), "{mark}: {text}");
    }
    assert!(!text.contains("abc"));
}

#[test]
fn tremolo_strokes_account_for_existing_flags_and_zero_means_no_stroke() {
    let text = convert_part(
        r#"<measure><attributes><divisions>2</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type>
          <notations><ornaments><tremolo>2</tremolo></ornaments></notations></note>
        <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type></note>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type>
          <notations><ornaments><tremolo>0</tremolo></ornaments></notations></note></measure>"#,
    );
    assert!(text.contains("< c' e' > 8 :32 f' 8"), "{text}");
    assert_eq!(text.matches(':').count(), 1);
}

#[test]
fn an_empty_bass_figure_adds_neither_a_track_nor_a_beat() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <figured-bass/><note><rest/><duration>1</duration></note></measure>"#,
    );
    assert!(
        text.contains("r 4") && !text.contains("FiguredBass"),
        "{text}"
    );
}

#[test]
fn harmony_labels_do_not_take_a_syllable_away_from_the_next_note() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><text>one</text></lyric></note>
      <harmony><root><root-step>G</root-step></root><kind>major</kind></harmony>
      <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><lyric><text>two</text></lyric></note>
      </measure>"#,
    );
    assert!(text.contains(r#""one" "two""#), "{text}");
}
