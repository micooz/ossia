use super::*;

#[test]
fn recording_delay_requires_one_numeric_field() {
    let convert_delay = |values: &[&str]| {
        let fields = values.iter().map(|value| format!(
            r#"<miscellaneous-field name="ossia:playback-lead-in-ms">{value}</miscellaneous-field>"#
        )).collect::<String>();
        let xml = format!(
            r#"<score-partwise>
            <identification><miscellaneous>{fields}</miscellaneous></identification>
            <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
            <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
            <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
            <type>quarter</type></note></measure></part></score-partwise>"#
        );
        convert(&xml, Options::default())
    };
    assert!(!convert_delay(&["0"]).unwrap().contains("Devnull"));
    assert!(
        convert_delay(&["328"])
            .unwrap()
            .contains(r"\grace { s4*328/225 }")
    );
    for value in ["-1", "4294967296", "2/3", r"1 \break"] {
        assert!(matches!(convert_delay(&[value]), Err(Error::Write(_))));
    }
    assert!(matches!(convert_delay(&["42", "42"]), Err(Error::Write(_))));
}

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

#[test]
fn octave_lines_wrap_only_the_marked_notes_and_leave_pitches_intact() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="down"/></direction-type></direction>
        <note><pitch><step>D</step><octave>6</octave></pitch><duration>1</duration></note>
        <note><pitch><step>E</step><octave>6</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    assert!(
        text.contains(r"c' 4 \ottava #1 d''' 4 e''' 4 \ottava #0 f' 4"),
        "{text}"
    );
}

#[test]
fn invalid_or_unpaired_octave_lines_report_the_written_measure() {
    for (start, stop) in [
        (
            r#"<octave-shift type="up" size="11"/>"#,
            r#"<octave-shift type="stop"/>"#,
        ),
        (
            r#"<octave-shift type="down"/>"#,
            r#"<octave-shift type="stop" size="27"/>"#,
        ),
        (
            r#"<octave-shift type="down" number="2"/>"#,
            r#"<octave-shift type="stop" number="1"/>"#,
        ),
        (r#"<octave-shift type="down"/>"#, ""),
        ("", r#"<octave-shift type="stop"/>"#),
        (r#"<octave-shift type="continue"/>"#, ""),
    ] {
        let xml = format!(
            r#"<score-partwise>
            <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
            <part id="P1"><measure number="7a"><attributes><divisions>1</divisions></attributes>
            <direction><direction-type>{start}</direction-type></direction>
            <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
            <direction><direction-type>{stop}</direction-type></direction>
            </measure></part></score-partwise>"#
        );
        let result = convert_with_diagnostics(&xml, Options::default()).unwrap();
        assert!(!result.source.contains(r"\ottava"));
        assert_eq!(result.diagnostics.len(), 1);
        let diagnostic = &result.diagnostics[0];
        assert_eq!(diagnostic.feature, "octave-shift");
        assert_eq!(diagnostic.measure.as_deref(), Some("7a"));
    }
}

#[test]
fn octave_lines_follow_the_named_voice_after_a_backup_and_stop_at_the_barline() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note>
        <backup><duration>4</duration></backup>
        <note><pitch><step>D</step><octave>6</octave></pitch><duration>4</duration><voice>2</voice></note>
        <backup><duration>4</duration></backup>
        <direction><direction-type><octave-shift type="down" size="22"/></direction-type><voice>2</voice></direction>
        </measure><measure number="2">
        <direction><direction-type><octave-shift type="stop"/></direction-type><voice>2</voice></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note></measure>"#,
    );
    assert!(text.contains(r"\ottava #3 d''' 1 \ottava #0"), "{text}");
    assert_eq!(text.matches(r"\ottava").count(), 2);
}

#[test]
fn concurrent_octave_lines_with_the_same_number_stay_on_their_own_staff() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions><staves>2</staves></attributes>
        <direction><direction-type><octave-shift type="up" number="2"/></direction-type><staff>2</staff></direction>
        <direction><direction-type><octave-shift type="down" number="2"/></direction-type><staff>1</staff></direction>
        <note><pitch><step>A</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><staff>1</staff></note>
        <direction><direction-type><octave-shift type="stop" number="2"/></direction-type><staff>1</staff></direction>
        <backup><duration>4</duration></backup>
        <note><pitch><step>C</step><octave>2</octave></pitch><duration>4</duration><voice>2</voice><staff>2</staff></note>
        <direction><direction-type><octave-shift type="stop" number="2"/></direction-type><staff>2</staff></direction>
        </measure>"#,
    );
    assert!(text.contains(r"\ottava #1 a'' 1 \ottava #0"), "{text}");
    assert!(text.contains(r"\ottava #-1 c, 1 \ottava #0"), "{text}");
}

#[test]
fn finale_includes_the_note_after_an_early_octave_stop() {
    let xml = r#"<score-partwise>
        <identification><encoding><software>Finale</software></encoding></identification>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><octave-shift type="up" size="15"/></direction-type></direction>
        <note><pitch><step>C</step><octave>2</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="continue"/></direction-type></direction>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <note><pitch><step>D</step><octave>2</octave></pitch><duration>1</duration></note>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration></note>
        </measure></part></score-partwise>"#;
    let result = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert!(result.diagnostics.is_empty());
    let text = result
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains(r"\ottava #-2 c, 4 d, 4 \ottava #0 e' 2"),
        "{text}"
    );
}

#[test]
fn overlapping_and_empty_octave_lines_do_not_replace_or_extend_a_valid_line() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><octave-shift type="down"/></direction-type></direction>
        <direction><direction-type><octave-shift type="up" number="2"/></direction-type></direction>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <direction><direction-type><octave-shift type="up"/></direction-type></direction>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure></part></score-partwise>"#;
    let result = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].feature, "octave-shift");
    let text = result
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains(r"\ottava #1 c'' 4 \ottava #0 f' 4"), "{text}");
}

#[test]
fn hairpins_switch_at_the_same_beat_and_stop_before_the_next_note() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction placement="above"><direction-type><wedge type="crescendo"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <direction placement="below"><direction-type><wedge type="diminuendo"/></direction-type></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(
        text.contains(r"<>^\< c' 4 d' 4 <>\! <>_\> e' 4 <>\! f' 4"),
        "{text}"
    );
}

#[test]
fn hairpins_cross_bars_and_continue_without_restarting() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><wedge type="diminuendo" number="3"/></direction-type></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note>
        </measure><measure number="2">
        <direction><direction-type><wedge type="continue" number="3"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration></note>
        <direction><direction-type><wedge type="stop" number="3"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration></note></measure>"#,
    );
    let (first, second) = text.split_once("%{ end measure").unwrap();
    assert!(
        first.contains(r"<>_\> e' 1") && second.contains(r"d' 2 <>\! c' 2"),
        "{text}"
    );
    assert_eq!(text.matches(r"\>").count(), 1);
    assert_eq!(
        text.matches(r#"\context Voice = "ossia-voice-1""#).count(),
        2
    );
}

#[test]
fn hairpins_select_the_named_voice_after_backup_without_consuming_other_spanners() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice></note>
        <backup><duration>4</duration></backup>
        <direction><direction-type><pedal type="start"/></direction-type></direction>
        <direction><direction-type><wedge type="crescendo"/></direction-type><voice>2</voice></direction>
        <note><pitch><step>A</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <direction><direction-type><pedal type="stop"/></direction-type></direction>
        <note><pitch><step>B</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice></note>
        </measure>"#,
    );
    assert!(text.contains(r"<>_\< a 2 <>\! b 2"), "{text}");
    assert!(
        text.contains(r"\sustainOn") && text.contains(r"\sustainOff"),
        "{text}"
    );
}

#[test]
fn missing_hairpin_endpoints_report_the_written_measure_without_changing_the_music() {
    let xml = |marks: &str| {
        format!(
            r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="7a"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type>{marks}</direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
        </measure></part></score-partwise>"#
        )
    };
    let plain = convert(&xml(""), Options::default()).unwrap();
    for marks in [
        r#"<wedge type="crescendo"/>"#,
        r#"<wedge type="stop"/>"#,
        r#"<wedge type="continue"/>"#,
        r#"<wedge type="diminuendo"/><wedge type="stop" number="2"/>"#,
        r#"<wedge type="crescendo"/><wedge type="stop"/>"#,
    ] {
        let report = convert_with_diagnostics(&xml(marks), Options::default()).unwrap();
        assert_eq!(report.diagnostics.len(), 1, "{marks}");
        let warning = &report.diagnostics[0];
        assert_eq!(warning.feature, "wedge");
        assert_eq!(warning.measure.as_deref(), Some("7a"));
        assert_eq!(report.source, plain, "{marks}");
    }
}

#[test]
fn hairpin_offsets_order_both_ends_inside_a_held_note() {
    let text = convert_part(
        r##"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
        <direction><direction-type><wedge type="stop" spread="20"/></direction-type><offset>-1</offset></direction>
        <direction><direction-type><wedge type="crescendo" color="#123456" niente="yes"/></direction-type><offset>-3</offset></direction>
        </measure>"##,
    );
    assert_eq!(text.matches(r"\after ").count(), 2);
    assert!(
        text.contains(
            r##"-\tweak color "#123456" -\tweak circled-tip ##t -\tweak height #1 _\< \after"##
        ),
        "{text}"
    );
    assert!(text.contains(r"\! { c' 1 }"), "{text}");
}

#[test]
fn hairpins_on_two_staves_with_the_same_number_close_independently() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions><staves>2</staves></attributes>
        <direction placement="above"><direction-type><wedge type="crescendo"/></direction-type><staff>1</staff></direction>
        <direction><direction-type><wedge type="diminuendo"/></direction-type><staff>2</staff></direction>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><staff>1</staff></note>
        <direction><direction-type><wedge type="stop"/></direction-type><staff>1</staff></direction>
        <backup><duration>4</duration></backup>
        <note><pitch><step>D</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice><staff>2</staff></note>
        <direction><direction-type><wedge type="stop"/></direction-type><staff>2</staff></direction>
        <note><rest/><duration>2</duration><voice>2</voice><staff>2</staff></note></measure>"#,
    );
    assert!(text.contains(r"<>^\< c'' 1 <>\!"), "{text}");
    assert!(text.contains(r"<>_\> d 2 <>\! r 2"), "{text}");
}

#[test]
fn hairpins_without_a_voice_prefer_the_next_attack_after_backup() {
    for duration in [3, 4] {
        let text = convert_part(&format!(
            r#"<measure><attributes><divisions>1</divisions></attributes>
            <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice></note>
            <backup><duration>{duration}</duration></backup>
            <direction><direction-type><wedge type="crescendo"/></direction-type></direction>
            <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice></note>
            <direction><direction-type><wedge type="stop"/></direction-type></direction>
            </measure>"#,
        ));
        assert!(text.contains(r"<>_\< d' 4 <>\!"), "{text}");
    }
}

#[test]
fn hairpin_stopping_at_the_next_barline_closes_after_the_previous_note() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><wedge type="crescendo"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
        </measure><measure number="2">
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>4</duration></note>
        </measure>"#,
    );
    assert!(text.contains(r"<>_\< c' 1 <>\!"), "{text}");
    assert_eq!(text.matches(r"\!").count(), 1);
}

#[test]
fn hairpin_spans_only_the_graces_between_its_marks_at_the_same_offset() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><grace slash="no"/><pitch><step>G</step><octave>4</octave></pitch><type>16th</type></note>
        <direction><direction-type><wedge type="diminuendo"/></direction-type></direction>
        <note><grace slash="no"/><pitch><step>F</step><octave>4</octave></pitch><type>16th</type></note>
        <note><grace slash="no"/><pitch><step>E</step><octave>4</octave></pitch><type>16th</type></note>
        <direction><direction-type><wedge type="stop" niente="yes"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(
        text.contains(
            r"g' 16 } \grace { <>-\tweak circled-tip ##t _\> f' 16 } \grace { e' 16 <>\! } d' 4"
        ),
        "{text}"
    );
}

#[test]
fn hairpin_decimal_offset_is_relative_to_divisions() {
    let text = convert_part(
        r#"<measure><attributes><divisions>8</divisions></attributes>
        <direction><direction-type><wedge type="diminuendo"/></direction-type><offset>8.1</offset></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>32</duration></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        </measure>"#,
    );
    assert!(
        text.contains(r"\after 1*81/320 _\> { c' 1 } <>\!"),
        "{text}"
    );
}

#[test]
fn overlapping_or_styled_hairpins_report_loss_without_dropping_the_valid_span() {
    for (start, loss) in [
        (
            r#"<wedge type="crescendo"/><wedge type="diminuendo" number="2"/>"#,
            "overlapping",
        ),
        (
            r#"<wedge type="crescendo" line-type="dashed"/>"#,
            "line style",
        ),
    ] {
        let xml = format!(
            r#"<score-partwise>
            <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
            <part id="P1"><measure number="5"><attributes><divisions>1</divisions></attributes>
            <direction><direction-type>{start}</direction-type></direction>
            <note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration></note>
            <direction><direction-type><wedge type="stop"/></direction-type></direction>
            </measure></part></score-partwise>"#
        );
        let report = convert_with_diagnostics(&xml, Options::default()).unwrap();
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(report.diagnostics[0].feature, "wedge");
        assert!(report.diagnostics[0].message.contains(loss));
        assert_eq!(report.source.matches(r"\<").count(), 1);
        assert_eq!(report.source.matches(r"\!").count(), 1);
        assert!(!report.source.contains(r"\>"));
    }
}

#[test]
fn ambiguous_hairpin_stop_does_not_close_either_voice() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><wedge type="crescendo"/></direction-type><voice>1</voice></direction>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice></note>
        <backup><duration>4</duration></backup>
        <direction><direction-type><wedge type="diminuendo"/></direction-type><voice>2</voice></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice></note>
        <direction><direction-type><wedge type="stop"/></direction-type><offset>-1</offset></direction>
        <direction><direction-type><wedge type="stop"/></direction-type><voice>2</voice></direction>
        <direction><direction-type><wedge type="stop"/></direction-type><voice>1</voice></direction>
        </measure></part></score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    assert!(report.diagnostics[0].message.contains("ambiguous"));
    assert_eq!(report.source.matches(r"\!").count(), 2);
    assert!(!report.source.contains(r"\after "));
}

#[test]
fn empty_hairpin_between_attacks_does_not_span_the_notes_in_reverse() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="3"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><wedge type="crescendo"/><wedge type="stop"/></direction-type></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure></part></score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].message, "empty hairpin omitted");
    assert!(!report.source.contains(r"\<"));
    assert!(!report.source.contains(r"\!"));
}

#[test]
fn cross_staff_tuplet_keeps_one_voice_and_returns_to_its_home_staff() {
    let xml = include_str!("fixtures/cross-staff-tuplet.musicxml");
    let text = convert(xml, Options::default()).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let (_, triplet) = text.split_once(r"\tuplet 3/2 {").unwrap();
    assert!(triplet.contains(r"\change Staff = PxtStaffx"), "{text}");
    assert!(triplet.contains(r"\change Staff = PxtStaffy"), "{text}");
    assert_eq!(text.matches(r"\tuplet").count(), 1);
    assert!(!text.contains("isolated beam"));
}

#[test]
fn blank_instrument_names_do_not_create_empty_staff_identifiers() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>
        </part-name><score-instrument id="I"><instrument-name>
        </instrument-name></score-instrument></score-part></part-list>
        <part id="P1"><measure><attributes><divisions>1</divisions></attributes>
        <note><rest/><duration>4</duration></note></measure></part></score-partwise>"#;
    let text = convert(xml, Options::default()).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(!text.contains(r"\new Staff = {"), "{text}");
}

#[test]
fn musicxml_byte_order_marks_are_decoded_strictly_before_parsing() {
    let score = r#"<score-partwise><work><work-title>练习 𝄞</work-title></work>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure><attributes><divisions>1</divisions></attributes>
        <note><rest/><duration>4</duration></note></measure></part></score-partwise>"#;
    let xml = format!(r#"<?xml version="1.0" encoding="UTF-16"?>{score}"#);
    let expected = convert(score, Options::default()).unwrap();
    for encode in [u16::to_le_bytes, u16::to_be_bytes] {
        let bytes: Vec<_> = std::iter::once(0xfeff)
            .chain(xml.encode_utf16())
            .flat_map(encode)
            .collect();
        let decoded = decode_musicxml(&bytes).unwrap();
        assert!(!decoded.contains("UTF-16"));
        assert_eq!(convert(&decoded, Options::default()).unwrap(), expected);
    }
    assert_eq!(decode_musicxml(score.as_bytes()).unwrap(), score);
    assert_eq!(
        decode_musicxml(b"\xef\xbb\xbf<score/>").unwrap(),
        "<score/>"
    );
    for bytes in [&b"\xff\xfe\x00"[..], b"\xfe\xff\xd8\x00", b"\xff\x80"] {
        assert!(decode_musicxml(bytes).is_err());
    }
}

#[test]
fn lyrics_follow_the_same_voice_and_verse_across_bars_and_rests() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
        <note><rest/><duration>1</duration><voice>2</voice></note>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice>
        <lyric number="1"><syllabic>begin</syllabic><text>mu</text></lyric>
        <lyric number="2"><text>say</text></lyric></note></measure>
        <measure number="2">
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice>
        <lyric number="1"><syllabic>end</syllabic><text>sic</text></lyric></note>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice>
        <lyric number="2"><text>hi</text></lyric></note></measure>"#,
    );
    assert_eq!(text.matches(r"\new Lyrics").count(), 2, "{text}");
    assert!(
        text.contains(r#"\skip 1*65536/262144 "mu"1*65536/262144 -- "sic"1*65536/262144"#),
        "{text}"
    );
    assert!(
        text.contains(r#""say"1*65536/262144 \skip 1*65536/262144 "hi"1*65536/262144"#),
        "{text}"
    );
}

#[test]
fn trill_extensions_share_one_symbol_and_end_on_the_written_grace() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><trill-mark placement="below"/><wavy-line type="start"/></ornaments></notations></note>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="continue" number="1"/></ornaments></notations></note>
        <note><grace/><pitch><step>E</step><octave>5</octave></pitch><type>16th</type>
          <notations><ornaments><wavy-line type="stop"/></ornaments></notations></note>
        </measure>"#,
    );
    assert_eq!(text.matches(r"\startTrillSpan").count(), 1, "{text}");
    assert!(!text.contains(r"\trill"), "{text}");
    assert!(text.contains(r"c'' 4 _\startTrillSpan"), "{text}");
    assert!(
        text.contains(r"\afterGrace { d'' 4 } { e'' 16 \stopTrillSpan }"),
        "{text}"
    );
}

#[test]
fn wavy_lines_without_trill_symbols_restart_on_the_same_note() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="start"/></ornaments></notations></note>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="stop"/><wavy-line type="start" placement="below"/></ornaments></notations></note>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="stop"/></ornaments></notations></note>
        </measure>"#,
    );
    assert_eq!(text.matches(r"\startTrillSpan").count(), 2, "{text}");
    assert_eq!(text.matches("bound-details.left.text ##f").count(), 2);
    assert!(text.contains(r"d'' 4 \stopTrillSpan -\tweak"), "{text}");
    assert!(
        text.contains(r"_\startTrillSpan e'' 4 \stopTrillSpan"),
        "{text}"
    );
}

#[test]
fn slide_and_glissando_use_the_starting_style_and_escape_the_label() {
    let text = convert_part(
        r##"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration>
          <notations><slide type="start" color="#ff0000" line-type="dashed">"a" \b</slide></notations></note>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration>
          <notations><slide type="stop" line-type="solid"/><glissando type="start"/></notations></note>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration>
          <notations><glissando type="stop"/></notations></note>
        </measure>"##,
    );
    assert_eq!(text.matches(r"\glissando").count(), 2, "{text}");
    assert!(text.contains(r##"color "#FF0000""##), "{text}");
    assert!(text.contains(r#""\"a\" \\b""#), "{text}");
    assert!(
        text.contains("style #'dashed-line") && text.contains("style #'zigzag"),
        "{text}"
    );
}

#[test]
fn missing_note_line_endpoints_leave_standalone_ornaments_intact() {
    let xml = r#"<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration>
        <notations><slide type="stop"/><ornaments><trill-mark/><wavy-line type="start"/></ornaments></notations></note>
        </measure></part></score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.diagnostics.len(), 2);
    assert!(report.source.contains(r"\trill"));
    assert!(!report.source.contains(r"\startTrillSpan") && !report.source.contains(r"\glissando"));
}

#[test]
fn whole_rest_glyphs_do_not_lengthen_short_bars_in_other_voices() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions>
        <time><beats>2</beats><beat-type>4</beat-type></time></attributes>
        <note><rest/><duration>1</duration><voice>1</voice><type>quarter</type></note>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice></note>
        <backup><duration>2</duration></backup>
        <note><rest measure="yes"/><duration>2</duration><voice>2</voice><type>whole</type></note>
        <backup><duration>2</duration></backup>
        <note><rest/><duration>2</duration><voice>3</voice><type>whole</type></note>
        </measure>"#,
    );
    assert_eq!(text.matches("r 2 ").count(), 2, "{text}");
    assert_eq!(text.matches("r 4 ").count(), 1, "{text}");
    assert!(!text.contains("r 1 "), "{text}");
}

#[test]
fn marked_pickup_rest_uses_its_actual_duration() {
    let text = convert_part(
        r#"<measure implicit="yes" number="0"><attributes><divisions>1</divisions>
        <time><beats>3</beats><beat-type>4</beat-type></time></attributes>
        <note><rest measure="yes"/><duration>1</duration><type>whole</type></note>
        </measure>"#,
    );
    assert!(text.contains("r 4 "), "{text}");
}

#[test]
fn trill_ends_inside_the_tuplet_on_its_last_note() {
    let xml = include_str!("fixtures/cross-staff-tuplet.musicxml")
        .replace(
            r#"<tuplet type="start"/>"#,
            r#"<tuplet type="start"/><ornaments><wavy-line type="start"/></ornaments>"#,
        )
        .replace(
            r#"<tuplet type="stop"/>"#,
            r#"<tuplet type="stop"/><ornaments><wavy-line type="stop"/></ornaments>"#,
        )
        .replace("<staff>1</staff>", "<staff>2</staff>");
    let text = convert(&xml, Options::default()).unwrap();
    let (_, triplet) = text.split_once(r"\tuplet 3/2").unwrap();
    assert!(
        triplet
            .split('}')
            .next()
            .unwrap()
            .contains(r"\stopTrillSpan"),
        "{text}"
    );
}

#[test]
fn slides_follow_adjacent_attacks_in_their_own_voice_after_backup() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice>
          <notations><slide type="start"/></notations></note>
        <backup><duration>1</duration></backup>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice></note>
        <note><pitch><step>G</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice>
          <notations><slide type="stop"/></notations></note>
        </measure>"#,
    );
    assert_eq!(text.matches(r"\glissando").count(), 1, "{text}");
}

#[test]
fn voices_with_lyric_extenders_are_distinct_even_with_equal_part_names() {
    let xml = r#"<score-partwise><part-list>
        <score-part id="P1"><part-name>Choir</part-name></score-part>
        <score-part id="P2"><part-name>Choir</part-name></score-part>
        </part-list><part id="P1"><measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice>
        <lyric><text>la</text><extend/></lyric></note></measure></part>
        <part id="P2"><measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice>
        <lyric><text>lu</text><extend/></lyric></note></measure></part></score-partwise>"#;
    let text = convert(xml, Options::default()).unwrap();
    let associated: Vec<_> = text
        .split(r"\set associatedVoice = ")
        .skip(1)
        .map(|part| part.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(associated.len(), 2, "{text}");
    assert_ne!(associated[0], associated[1]);
    for name in associated {
        assert_eq!(text.matches(name).count(), 2, "{text}");
    }
}

#[test]
fn delayed_hairpins_use_written_time_inside_the_tuplet_and_real_time_outside() {
    let xml = include_str!("fixtures/tuplet-hairpin.musicxml");
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let text = report
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains(r"\tuplet 3/2 { \after 1*16384/262144 _\<"),
        "{text}"
    );
    assert!(
        text.contains(r"\after 1*16384/262144 \! { e'' 8 } }"),
        "{text}"
    );
    assert!(
        text.contains(r"\after 1*65536/262144 _\> { f'' 4 }"),
        "{text}"
    );

    // Without a displayed tuplet, the writer puts the ratio on the note only.
    let implicit = xml
        .replace(r#"<tuplet type="start"/>"#, "")
        .replace(r#"<tuplet type="stop"/>"#, "");
    let plain = convert(&implicit, Options::default()).unwrap();
    assert_eq!(plain.matches(r"\after 1*1/24").count(), 2, "{plain}");
}

#[test]
fn single_trill_has_separate_symbol_and_line_colors_and_ignores_hidden_endpoints() {
    let text = convert_part(
        r##"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration>
          <notations><ornaments><trill-mark color="#FF0000"/><wavy-line type="start" color="#008800"/>
          <wavy-line type="stop"/></ornaments></notations></note>
        <note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration>
          <notations><slide type="start"/></notations></note>
        <note print-object="no"><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration>
          <notations><slide type="stop"/></notations></note>
        </measure>"##,
    );
    assert!(
        text.contains(r##"\with-color "#FF0000""##) && text.contains(r##"\tweak color "#008800""##),
        "{text}"
    );
    assert!(text.contains(r"\startTrillSpan <>\stopTrillSpan"), "{text}");
    assert!(!text.contains(r"\glissando"), "{text}");
}

#[test]
fn lyric_extension_end_does_not_create_an_extra_syllable_or_verse() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice>
          <lyric number="2"><text>sing</text><extend type="start"/></lyric></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice>
          <lyric number="2"><extend type="stop"/></lyric></note>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice>
          <lyric number="2"><text>on</text></lyric></note>
        </measure>"#,
    );
    assert_eq!(text.matches(r"\new Lyrics").count(), 1);
    assert!(
        text.contains(r#""sing"1*65536/262144 __ \skip 1*65536/262144 "on""#),
        "{text}"
    );
}

#[test]
fn mapped_kit_keeps_the_melody_and_resolves_each_chord_member_by_id() {
    let xml = include_str!("fixtures/drum-kit.musicxml");
    let result = convert_with_diagnostics(xml, Options::default()).unwrap();
    let ly = result
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        ly.contains(r"\new DrumStaff") && ly.contains(r"\drummode"),
        "{ly}"
    );
    assert!(ly.contains(r"\new Staff") && ly.contains("d' 1"), "{ly}");
    assert!(
        ly.contains("< sn hhc >") && ly.matches("bd2").count() == 2,
        "{ly}"
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[test]
fn drum_identity_uses_explicit_midi_then_name_and_never_display_position() {
    let xml = r#"<score-partwise><part-list><score-part id="D"><part-name>Kit</part-name>
        <score-instrument id="S"><instrument-name>Snare Drum</instrument-name></score-instrument>
        </score-part></part-list><part id="D"><measure number="1">
        <attributes><divisions>1</divisions></attributes>
        <note><unpitched/><duration>1</duration><notehead parentheses="yes">normal</notehead></note>
        </measure></part></score-partwise>"#;
    for (assignment, expected) in [("", "sn"), ("37", "bd"), ("0", ""), ("128", "")] {
        let midi = if assignment.is_empty() {
            String::new()
        } else {
            format!(
                r#"<midi-instrument id="S"><midi-unpitched>{assignment}</midi-unpitched></midi-instrument>"#
            )
        };
        let input = xml.replace("</score-part>", &format!("{midi}</score-part>"));
        let result = convert_with_diagnostics(&input, Options::default()).unwrap();
        if expected.is_empty() {
            assert!(!result.source.contains("DrumStaff"));
            assert!(result.diagnostics.iter().any(|d| d.feature == "unpitched"));
        } else {
            assert!(
                result
                    .source
                    .contains(&format!(r"\parenthesize {expected}4")),
                "{}",
                result.source
            );
        }
    }
}

#[test]
fn ambiguous_or_non_kit_instruments_keep_their_notation() {
    for definition in [
        r#"<score-instrument id="A"><instrument-name>Snare</instrument-name></score-instrument>
           <score-instrument id="A"><instrument-name>Kick</instrument-name></score-instrument>"#,
        r#"<score-instrument id="A"><instrument-name>Snare</instrument-name></score-instrument>
           <midi-instrument id="A"><midi-unpitched>39</midi-unpitched></midi-instrument>
           <midi-instrument id="A"><midi-unpitched>37</midi-unpitched></midi-instrument>"#,
        r#"<score-instrument id="A"><instrument-name>Triangle</instrument-name></score-instrument>
           <midi-instrument id="A"><midi-unpitched>82</midi-unpitched></midi-instrument>"#,
        r#"<score-instrument id="A"><instrument-name>Unknown</instrument-name>
           <instrument-sound>strings.snare</instrument-sound></score-instrument>"#,
    ] {
        let xml = format!(
            r#"<score-partwise><part-list><score-part id="P"><part-name>Percussion</part-name>
            {definition}</score-part></part-list><part id="P"><measure number="3">
            <attributes><divisions>1</divisions></attributes>
            <note><unpitched><display-step>F</display-step><display-octave>5</display-octave></unpitched>
            <duration>1</duration><instrument id="A"/><notehead parentheses="yes">diamond</notehead></note>
            </measure></part></score-partwise>"#
        );
        let result = convert_with_diagnostics(&xml, Options::default()).unwrap();
        assert!(!result.source.contains("DrumStaff"), "{}", result.source);
        assert!(result.source.contains("f'' 4"), "{}", result.source);
        assert!(
            result.source.contains("\\parenthesize") && result.source.contains("harmonic-mixed"),
            "{}",
            result.source
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.feature == "unpitched" && d.measure.as_deref() == Some("3"))
        );
    }
}

#[test]
fn reports_omitted_tempo_and_conflicting_note_lengths_at_the_written_measure() {
    let score = r#"<score-partwise>
      <part-list><score-part id="V"><part-name>Voice</part-name></score-part></part-list>
      <part id="V"><measure number="7b"><attributes><divisions>8</divisions></attributes>
        <direction><direction-type><metronome><beat-unit>quarter</beat-unit>
          <per-minute>ca. 100</per-minute></metronome></direction-type></direction>
        <note><grace/><pitch><step>B</step><octave>3</octave></pitch><type>16th</type></note>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration><type>half</type></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>8</duration><type>half</type></note>
      </measure></part></score-partwise>"#;
    let result = convert_with_diagnostics(score, Options::default()).unwrap();
    let losses: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| (d.measure.as_deref(), d.feature))
        .collect();
    assert_eq!(
        losses,
        [(Some("7b"), "per-minute"), (Some("7b"), "duration")]
    );

    let consistent = score.replace("ca. 100", "100").replace("half", "quarter");
    let result = convert_with_diagnostics(&consistent, Options::default()).unwrap();
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[test]
fn incoming_cross_staff_notes_protect_only_their_destination_measure() {
    let upper = r#"<backup><duration>3</duration></backup>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>3</duration><voice>1</voice><type>quarter</type><staff>1</staff>
        <notations><articulations><staccato/></articulations></notations></note>
        <backup><duration>3</duration></backup>
        <note print-object="no"><rest/><duration>3</duration><voice>2</voice><type>quarter</type><staff>1</staff></note>"#;
    let xml = include_str!("fixtures/cross-staff-tuplet.musicxml");
    let (first, _) = xml.split_once("</measure>").unwrap();
    let xml = format!(
        r#"{first}{upper}</measure>
        <measure number="2">
        <note><pitch><step>C</step><octave>3</octave></pitch><duration>3</duration><voice>5</voice><type>quarter</type><staff>2</staff></note>
        {upper}</measure></part></score-partwise>"#
    );
    let text = convert(&xml, Options::default()).unwrap();
    assert!(text.contains(r"\change Staff"), "{text}");
    let marks: Vec<_> = text
        .lines()
        .filter(|line| line.contains(r"\staccato"))
        .map(|line| line.contains("calc-direction"))
        .collect();
    assert_eq!(marks, [false, true], "{text}");
}

#[test]
fn beamed_graces_share_one_command_and_keep_all_three_beam_levels() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><grace slash="yes"/><pitch><step>D</step><octave>5</octave></pitch><type>32nd</type>
          <beam number="1">begin</beam><beam number="2">begin</beam><beam number="3">begin</beam></note>
        <note><grace slash="yes"/><pitch><step>E</step><octave>5</octave></pitch><type>32nd</type>
          <beam number="1">end</beam><beam number="2">end</beam><beam number="3">end</beam></note>
        <note><pitch><step>F</step><octave>5</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(text.contains(r"\acciaccatura { \set stemRightBeamCount = #3 d'' 32 [ \set stemLeftBeamCount = #3 e'' 32 ] } f'' 4"), "{text}");
}

#[test]
fn beamed_graces_keep_chords_mixed_lengths_and_hooks() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><grace slash="no"/><pitch><step>C</step><octave>4</octave></pitch><type>eighth</type><beam>begin</beam></note>
        <note><grace slash="no"/><chord/><pitch><step>E</step><octave>4</octave></pitch><type>eighth</type></note>
        <note><grace slash="no"/><pitch><step>D</step><octave>4</octave></pitch><type>16th</type><beam>continue</beam><beam number="2">begin</beam></note>
        <note><grace slash="no"/><pitch><step>F</step><octave>4</octave></pitch><type>32nd</type><beam>end</beam><beam number="2">end</beam><beam number="3">backward hook</beam></note>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(text.contains(r"\grace { \set stemRightBeamCount = #1 < c' e' > 8 [ \set stemLeftBeamCount = #1 \set stemRightBeamCount = #2 d' 16 \set stemLeftBeamCount = #3 f' 32 ] } g' 4"), "{text}");
}

#[test]
fn incomplete_grace_beams_do_not_cross_unmarked_notes_or_attacks() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><grace/><pitch><step>C</step><octave>4</octave></pitch><type>16th</type><beam>begin</beam></note>
        <note><grace/><pitch><step>D</step><octave>4</octave></pitch><type>16th</type></note>
        <note><grace/><pitch><step>E</step><octave>4</octave></pitch><type>16th</type><beam>end</beam></note>
        <note><grace/><pitch><step>F</step><octave>4</octave></pitch><type>16th</type><beam>begin</beam></note>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration></note>
        <note><grace/><pitch><step>A</step><octave>4</octave></pitch><type>16th</type><beam>end</beam></note>
        <note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(text.contains(r"\acciaccatura { c' 16 } \acciaccatura { d' 16 } \acciaccatura { e' 16 } \acciaccatura { f' 16 } g' 4 \acciaccatura { a' 16 } b' 4"), "{text}");
}

#[test]
fn after_grace_beams_stay_inside_their_own_anchor() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <note><grace steal-time-previous="20"/><pitch><step>D</step><octave>4</octave></pitch><type>eighth</type><beam>begin</beam></note>
        <note><grace steal-time-previous="20"/><pitch><step>E</step><octave>4</octave></pitch><type>eighth</type><beam>end</beam></note>
        <note><grace steal-time-following="20"/><pitch><step>F</step><octave>4</octave></pitch><type>eighth</type></note>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(text.contains(r"\afterGrace { c' 4 } { \set stemRightBeamCount = #1 d' 8 [ \set stemLeftBeamCount = #1 e' 8 ] } \acciaccatura { f' 8 } g' 4"), "{text}");
}

#[test]
fn shared_repeats_keep_one_boundary_at_leading_graces() {
    let part = |id: &str, endings: bool, grace: &str| {
        let ending = |number, kind| {
            if endings {
                format!(r#"<ending number="{number}" type="{kind}"/>"#)
            } else {
                String::new()
            }
        };
        let note = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>";
        format!(
            r#"<part id="{id}">
        <measure number="1"><attributes><divisions>1</divisions><time><beats>1</beats><beat-type>4</beat-type></time></attributes>{note}</measure>
        <measure number="2"><barline location="left">{}</barline>{note}
        <barline location="right">{}<repeat direction="backward"/></barline></measure>
        <measure number="3"><barline location="left">{}</barline>{note}
        <barline location="right">{}</barline></measure>
        <measure number="4">{grace}{note}</measure>
        <measure number="5"><barline location="left"><repeat direction="forward"/></barline>{grace}{note}</measure>
        <measure number="6">{note}<barline location="right"><repeat direction="backward"/></barline></measure>
        </part>"#,
            ending(1, "start"),
            ending(1, "stop"),
            ending(2, "start"),
            ending(2, "stop")
        )
    };
    let grace = r#"<note><grace slash="yes"/><pitch><step>D</step><octave>4</octave></pitch><type>32nd</type></note>"#;
    for (upper, lower) in [(grace, ""), ("", grace), ("", ""), (grace, grace)] {
        let xml = format!(
            r#"<score-partwise><part-list>
        <score-part id="P1"><part-name>Upper</part-name></score-part>
        <score-part id="P2"><part-name>Lower</part-name></score-part></part-list>{}{}</score-partwise>"#,
            part("P1", true, upper),
            part("P2", false, lower)
        );
        let text = convert(&xml, Options::default()).unwrap();
        assert_eq!(text.matches(r"\alternative").count(), 2, "{text}");
        assert_eq!(text.matches(r"\volta 2").count(), 2);
        assert_eq!(text.matches("} }  %{ end measure 3").count(), 2);
        assert!(!text.contains(r#"\bar "|"  %{ end measure 4"#));
        assert_eq!(text.matches(r"\repeat volta 2").count(), 4);
        assert_eq!(
            text.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .matches(r"\grace { s")
                .count(),
            usize::from(upper != lower)
        );
        let mismatched = xml.replacen(
            r#"<repeat direction="backward"/>"#,
            r#"<repeat direction="backward" times="3"/>"#,
            1,
        );
        let independent = convert(&mismatched, Options::default()).unwrap();
        assert_eq!(independent.matches(r"\alternative").count(), 1);
    }
}

#[test]
fn forced_breaks_precede_the_whole_grace_group() {
    for (attribute, command) in [("new-system", r"\break"), ("new-page", r"\pageBreak")] {
        let text = convert_part(&format!(
            r#"
        <measure number="1"><attributes><divisions>1</divisions><time><beats>1</beats><beat-type>4</beat-type></time></attributes>
        <note><rest/><duration>1</duration></note></measure>
        <measure number="2"><print {attribute}="yes"/>
        <note><grace/><pitch><step>D</step><octave>4</octave></pitch><type>16th</type></note>
        <note><grace/><pitch><step>E</step><octave>4</octave></pitch><type>16th</type></note>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#
        ));
        assert!(
            text.contains(&format!(r"\grace {{ {command} s1*32768/262144 }}")),
            "{text}"
        );
        assert_eq!(text.matches(command).count(), 1);
        assert!(!text.contains(r#"\bar "|" %{ end measure 1"#));
    }
}

#[test]
fn signature_changes_precede_graces_at_repeat_starts_and_inside_bars() {
    let note = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>";
    let grace =
        "<note><grace/><pitch><step>D</step><octave>4</octave></pitch><type>32nd</type></note>";
    for (attribute, command) in [
        (
            "<time><beats>3</beats><beat-type>4</beat-type></time>",
            r"\set Staff.timeSignature = 3/4",
        ),
        ("<key><fifths>1</fifths></key>", r"\key g \major"),
        (
            "<clef><sign>F</sign><line>4</line></clef>",
            r#"\clef "bass""#,
        ),
    ] {
        for preceding in ["", note] {
            let text = convert_part(&format!(
                r#"
            <measure number="1"><attributes><divisions>1</divisions><time><beats>1</beats><beat-type>4</beat-type></time></attributes>{note}</measure>
            <measure number="2"><barline location="left"><repeat direction="forward"/></barline>
            {preceding}<attributes>{attribute}</attributes>{grace}{note}
            <barline location="right"><repeat direction="backward"/></barline></measure>"#
            ));
            assert!(
                text.contains(&format!(r"\grace {{ {command} s1*8192/262144 }}")),
                "{text}"
            );
            assert_eq!(text.matches(command).count(), 1);
            if attribute.starts_with("<time>") {
                assert!(
                    text.contains(
                        r"} \unset Staff.timeSignature \once \omit Staff.TimeSignature \time 3/4"
                    ),
                    "{text}"
                );
                assert_eq!(text.matches(r"\time 3/4").count(), 1);
            }
        }
    }
}

#[test]
fn simultaneous_signatures_use_the_longest_grace_across_staves() {
    let part = |id, graces: &str| {
        format!(
            r#"<part id="{id}"><measure number="1">
        <attributes><divisions>1</divisions><key><fifths>2</fifths></key>
        <time><beats>1</beats><beat-type>4</beat-type></time><clef><sign>F</sign><line>4</line></clef></attributes>
        <direction><direction-type><words>cantabile</words></direction-type></direction>
        {graces}<note><pitch><step>A</step><octave>2</octave></pitch><duration>1</duration></note>
        </measure></part>"#
        )
    };
    let grace =
        "<note><grace/><pitch><step>B</step><octave>2</octave></pitch><type>16th</type></note>";
    for lower in ["", grace] {
        let xml = format!(
            r#"<score-partwise><part-list>
        <score-part id="P1"><part-name>Upper</part-name></score-part>
        <score-part id="P2"><part-name>Lower</part-name></score-part></part-list>{}{}</score-partwise>"#,
            part("P1", &grace.repeat(2)),
            part("P2", lower)
        );
        let output = convert(&xml, Options::default()).unwrap();
        let text = output.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            text.matches(r#"\grace { \clef "bass" \key d \major \set Staff.timeSignature = 1/4 s1*32768/262144 }"#)
                .count(),
            2,
            "{text}"
        );
        assert_eq!(text.matches("cantabile").count(), 2);
    }
}

#[test]
fn after_grace_does_not_pull_a_later_clef_off_the_beat() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <note><grace steal-time-previous="20"/><pitch><step>D</step><octave>4</octave></pitch><type>16th</type></note>
        <attributes><clef><sign>F</sign><line>4</line></clef></attributes>
        <note><pitch><step>E</step><octave>3</octave></pitch><duration>1</duration></note></measure>"#,
    );
    assert!(text.contains(r"\afterGrace"), "{text}");
    assert!(text.contains(r#"s1*65536/262144 \clef "bass""#), "{text}");
}
