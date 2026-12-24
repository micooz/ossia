use super::*;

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
