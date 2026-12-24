use super::*;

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
