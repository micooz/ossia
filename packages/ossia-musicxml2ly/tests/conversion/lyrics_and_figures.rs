use super::*;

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
fn hidden_lyric_anchors_keep_playback_and_a_timed_lyric_line() {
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
        text.contains(r"\hideNotes d' 4")
            && text.contains(r"\hideNotes e' 4")
            && !text.contains(r"\addlyrics"),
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
