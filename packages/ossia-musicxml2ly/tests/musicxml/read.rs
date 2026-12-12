use super::*;

fn parse_measure(xml: &str) -> Result<MeasureIr> {
    Ok(parse_measure_with_spanners(xml)?.0)
}

fn parse_measure_with_spanners(xml: &str) -> Result<(MeasureIr, Vec<Building>)> {
    let measure = Xml::parse(xml)?;
    let mut importer = Importer::default();
    let part_xml = Xml::default();
    let score_part = Xml::default();
    let mut part = PartParser::new(&mut importer, &part_xml, &score_part, "P1");
    let mut parser = MeasureParser::new(&mut part, &measure);
    parser.parse()?;
    Ok((parser.measure, importer.state.spanners))
}

#[test]
fn backup_and_forward_place_a_hidden_rest_in_the_second_voice() {
    let measure = parse_measure(
        r#"<measure>
            <attributes><divisions>4</divisions></attributes>
            <note><rest/><duration>8</duration><voice>1</voice></note>
            <backup><duration>8</duration></backup>
            <forward><duration>2</duration><voice>2</voice></forward>
            <note><pitch><step>D</step><octave>4</octave></pitch>
                <duration>4</duration><voice>2</voice></note>
        </measure>"#,
    )
    .unwrap();
    assert_eq!(measure.voices.len(), 2);
    assert_eq!(measure.highest_time(), 2.0);
    let lower = measure.voices.iter().find(|voice| voice.id == "2").unwrap();
    let [gap, note] = lower.items.as_slice() else {
        panic!("expected a gap and a note");
    };
    assert!(matches!(&gap.element, StreamElement::Rest(rest) if rest.hidden()));
    assert_eq!(gap.offset, 0.0);
    assert_eq!(gap.element.quarter_length(), 0.5);
    assert_eq!(note.offset, 0.5);
    assert_eq!(note.element.quarter_length(), 1.0);
}

#[test]
fn a_chord_advances_the_cursor_once_and_a_grace_note_takes_no_time() {
    let measure = parse_measure(
        r#"<measure>
            <attributes><divisions>2</divisions></attributes>
            <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration></note>
            <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration></note>
            <note><grace slash="no"/><pitch><step>D</step><octave>4</octave></pitch><type>16th</type></note>
            <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    )
    .unwrap();
    let [chord, grace, main] = measure.items.as_slice() else {
        panic!("expected a chord, grace note and main note");
    };
    assert!(matches!(&chord.element, StreamElement::Chord(c) if c.notes().len() == 2));
    assert_eq!((chord.offset, grace.offset, main.offset), (0.0, 1.0, 1.0));
    let duration = grace.element.duration().unwrap();
    assert!(!duration.grace().unwrap().slash());
    assert_eq!(duration.type_and_dots(), Some((DurationType::Sixteenth, 0)));
    assert_eq!(measure.highest_time(), 1.5);
}

#[test]
fn mismatched_ticks_control_onset_without_rewriting_the_note_value() {
    let measure = parse_measure(
        r#"<measure>
            <attributes><divisions>8</divisions></attributes>
            <note><pitch><step>F</step><octave>4</octave></pitch>
                <duration>7</duration><type>quarter</type></note>
            <note><rest/><duration>1</duration></note>
        </measure>"#,
    )
    .unwrap();
    let duration = measure.items[0].element.duration().unwrap();
    assert_eq!(duration.type_and_dots(), Some((DurationType::Quarter, 0)));
    assert_eq!(measure.items[1].offset, 0.875);
    assert_eq!(measure.highest_time(), 1.0);
}

#[test]
fn invalid_note_duration_is_reported_instead_of_becoming_a_zero_length_event() {
    let error = parse_measure("<measure><note><rest/><duration>abc</duration></note></measure>")
        .unwrap_err();
    assert!(matches!(error, Error::MusicXml(_)));
    assert!(error.to_string().contains("<duration>"));
}

const COMMON_TIME: FitAsked = FitAsked {
    highest: 4.0,
    bar_length: 4.0,
    has_notes: true,
    at_start: false,
    last_was_short: false,
};

#[test]
fn opening_pickup_pads_the_left_without_delaying_the_next_bar() {
    let fit = measure_fit(&FitAsked {
        highest: 1.0,
        at_start: true,
        ..COMMON_TIME
    });
    assert_eq!(
        fit,
        MeasureFit {
            shift: 1.0,
            padding_left: Some(3.0),
            ..Default::default()
        }
    );
}

#[test]
fn consecutive_short_measures_pad_opposite_sides() {
    let first = measure_fit(&FitAsked {
        highest: 3.0,
        ..COMMON_TIME
    });
    assert_eq!(first.padding_right, Some(1.0));
    assert_eq!(first.padding_left, None);
    let next = measure_fit(&FitAsked {
        highest: 1.0,
        last_was_short: first.last_was_short,
        ..COMMON_TIME
    });
    assert_eq!(next.padding_left, Some(3.0));
    assert_eq!(next.padding_right, None);
    assert!(!next.last_was_short);
    assert_eq!(first.shift + next.shift, 4.0);
}

#[test]
fn empty_measure_fills_a_bar_and_clears_the_short_measure_flag() {
    let fit = measure_fit(&FitAsked {
        highest: 0.0,
        has_notes: false,
        last_was_short: true,
        ..COMMON_TIME
    });
    assert_eq!(
        fit,
        MeasureFit {
            shift: 4.0,
            fill_with_rest: true,
            ..Default::default()
        }
    );
}

#[test]
fn overfull_measures_keep_rhythmic_offsets_but_discard_small_irregular_excess() {
    for excess in [1.0 / 16.0, 1.0 / 12.0, 0.51] {
        let highest = 4.0 + excess;
        let fit = measure_fit(&FitAsked {
            highest,
            ..COMMON_TIME
        });
        assert_eq!(fit.shift, highest);
        assert!(!fit.overfull_ignored);
    }
    let fit = measure_fit(&FitAsked {
        highest: 4.01,
        ..COMMON_TIME
    });
    assert_eq!(fit.shift, 4.0);
    assert!(fit.overfull_ignored);
}

#[test]
fn additive_meter_keeps_the_primary_groups_before_an_interchangeable_meter() {
    let xml = Xml::parse(
        "<time><beats>2</beats><beat-type>4</beat-type><beats>3</beats><beat-type>8</beat-type>
        <interchangeable><beats>7</beats><beat-type>8</beat-type></interchangeable></time>",
    )
    .unwrap();
    let meter = time_signature(&xml).unwrap().unwrap();
    assert_eq!(meter.ratio_string(), "2/4+3/8");
    assert_eq!(meter.bar_quarter_length(), 3.5);
}

#[test]
fn quarter_tone_alteration_and_cautionary_display_are_independent() {
    let mut note = Xml::parse(
        r#"<note><pitch><step>C</step><alter>0.5</alter><octave>4</octave></pitch>
            <accidental parentheses="yes">quarter-sharp</accidental></note>"#,
    )
    .unwrap();
    let shown = pitch_of(&note).unwrap();
    let accidental = shown.written_accidental().unwrap();
    assert_eq!(accidental.display_status(), Some(true));
    assert_eq!(accidental.display_style(), "parentheses");
    assert_eq!(shown.ps(), 60.5);

    note.children.retain(|child| child.tag != "accidental");
    let implicit = pitch_of(&note).unwrap();
    assert_eq!(implicit.ps(), 60.5);
    assert_eq!(
        implicit.written_accidental().unwrap().display_status(),
        Some(false)
    );
}

#[test]
fn simultaneous_tie_stop_and_start_keep_notation_on_the_continuation() {
    let note = Xml::parse(
        r#"<note><tie type="stop"/><tie type="start"/>
            <notations><tied type="start" line-type="dashed" orientation="under"/></notations>
        </note>"#,
    )
    .unwrap();
    let tie = tie_of(&note).unwrap();
    assert_eq!(tie.tie_type(), TieType::Continue);
    assert_eq!(tie.style(), TieStyle::Dashed);
    assert_eq!(tie.placement(), Some(Placement::Below));
}

fn slur_stop(voice: &str) -> EngravingSlurMark {
    EngravingSlurMark {
        time: 1.0,
        uid: 3,
        number: Some("1".into()),
        voice: voice.into(),
        pitch: None,
        start: false,
        placement: None,
        line_type: None,
    }
}

#[test]
fn slur_closes_in_the_same_voice_when_a_number_is_reused() {
    let mut start = Building::new(SpannerKind::Slur, Some("1"));
    start.add(1);
    let mut other = Building::new(SpannerKind::Slur, Some("1"));
    other.add(2);
    let mut open = vec![("upper".into(), start), ("lower".into(), other)];
    let mut closed = Vec::new();
    close_engraving_slur(slur_stop("lower"), &mut open, &mut closed);
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].1.uids, [1]);
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].uids, [2, 3]);
    assert!(closed[0].complete);
}

#[test]
fn cross_voice_slur_requires_a_unique_start_with_the_same_number() {
    let stop = slur_stop("lower");
    let mut open = vec![("lower".into(), Building::new(SpannerKind::Slur, Some("2")))];
    assert_eq!(matching_engraving_slur(&stop, &open), None);
    open.push(("upper".into(), Building::new(SpannerKind::Slur, Some("1"))));
    assert_eq!(matching_engraving_slur(&stop, &open), Some(1));
    open.push(("middle".into(), Building::new(SpannerKind::Slur, Some("1"))));
    assert_eq!(matching_engraving_slur(&stop, &open), None);
}

#[test]
fn harmony_preserves_the_slash_bass_altered_extension_and_offset() {
    let measure = parse_measure(
        r#"<measure>
            <attributes><divisions>4</divisions></attributes>
            <harmony>
                <root><root-step>B</root-step><root-alter>-1</root-alter></root>
                <kind text="7">dominant</kind>
                <bass><bass-step>D</bass-step></bass>
                <degree><degree-value>9</degree-value><degree-alter>-1</degree-alter>
                    <degree-type>add</degree-type></degree>
                <offset>2</offset>
            </harmony>
            <note><rest/><duration>4</duration></note>
        </measure>"#,
    )
    .unwrap();
    let StreamElement::ChordSymbol(symbol) = &measure.items[0].element else {
        panic!("expected a chord symbol");
    };
    assert_eq!(measure.items[0].offset, 0.5);
    assert_eq!(measure.items[1].offset, 0.0);
    assert_eq!(symbol.root().name(), "Bb");
    assert_eq!(symbol.bass().unwrap().name(), "D");
    assert_eq!(symbol.kind(), "dominant-seventh");
    let [ninth] = symbol.chord_step_modifications() else {
        panic!("expected a single added ninth");
    };
    assert_eq!(
        ninth.modification_type(),
        crate::chordsymbol::ChordStepModificationType::Add
    );
    assert_eq!(ninth.degree(), 9);
    assert_eq!(ninth.interval().semitones(), -1.0);
}

#[test]
fn harmony_inversion_supplies_a_bass_only_when_none_is_written() {
    for (bass, expected) in [("", "E"), ("<bass><bass-step>G</bass-step></bass>", "G")] {
        let measure = parse_measure(&format!(
            "<measure><harmony><root><root-step>C</root-step></root>
            <kind>major</kind><inversion>1</inversion>{bass}</harmony></measure>"
        ))
        .unwrap();
        let StreamElement::ChordSymbol(symbol) = &measure.items[0].element else {
            panic!("expected a chord symbol");
        };
        assert_eq!(symbol.bass().unwrap().name(), expected);
    }
}

#[test]
fn a_key_without_a_mode_preserves_the_signature_without_assuming_major() {
    let unspecified = Xml::parse("<key><fifths>-2</fifths></key>").unwrap();
    let StreamElement::KeySignature(signature) = key_signature(&unspecified).unwrap() else {
        panic!("expected a key signature without a tonic");
    };
    assert_eq!(signature.sharps(), -2);
    let minor = Xml::parse("<key><fifths>-2</fifths><mode>minor</mode></key>").unwrap();
    let StreamElement::Key(key) = key_signature(&minor).unwrap() else {
        panic!("expected a minor key");
    };
    assert_eq!(key.tonic().name(), "G");
    assert_eq!(key.mode(), "minor");
}

#[test]
fn nontraditional_key_octaves_refer_to_the_written_order_of_alterations() {
    let xml = Xml::parse(
        r#"<key>
            <key-step>E</key-step><key-alter>-1</key-alter>
            <key-step>F</key-step><key-alter>1</key-alter>
            <key-octave number="2">5</key-octave>
            <key-octave number="1">3</key-octave>
        </key>"#,
    )
    .unwrap();
    let StreamElement::KeySignature(signature) = key_signature(&xml).unwrap() else {
        panic!("expected a nontraditional signature");
    };
    assert!(signature.is_non_traditional());
    let pitches = signature.altered_pitches().unwrap();
    assert_eq!(
        pitches
            .iter()
            .map(Pitch::name_with_octave)
            .collect::<Vec<_>>(),
        ["Eb3", "F#5"]
    );
}

#[test]
fn nontraditional_key_rejects_a_step_without_an_alteration() {
    let xml = Xml::parse("<key><key-step>G</key-step></key>").unwrap();
    assert!(matches!(key_signature(&xml), Err(Error::MusicXml(_))));
}

#[test]
fn transpose_combines_octave_change_with_diatonic_and_chromatic_steps() {
    let xml = Xml::parse(
        "<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic>
        <octave-change>-1</octave-change></transpose>",
    )
    .unwrap();
    let interval = transpose_interval(&xml).unwrap();
    assert_eq!(interval.directed_name(), "M-9");
    assert_eq!(interval.semitones(), -14.0);
}

#[test]
fn chromatic_only_transpose_keeps_the_octave_change() {
    let xml = Xml::parse(
        "<transpose><chromatic>3</chromatic><octave-change>1</octave-change></transpose>",
    )
    .unwrap();
    assert_eq!(transpose_interval(&xml).unwrap().semitones(), 15.0);
}

#[test]
fn rejects_transpose_values_that_overflow_the_interval() {
    for fields in [
        "<chromatic>0</chromatic><octave-change>2147483647</octave-change>",
        "<chromatic>2147483647</chromatic><octave-change>1</octave-change>",
        "<diatonic>-2147483648</diatonic><chromatic>-1</chromatic>",
    ] {
        let xml = Xml::parse(&format!("<transpose>{fields}</transpose>")).unwrap();
        assert!(
            matches!(transpose_interval(&xml), Err(Error::MusicXml(_))),
            "{fields}"
        );
    }
}

#[test]
fn accidental_marks_belong_to_the_preceding_ornament_and_correct_turn_neighbour() {
    let measure = parse_measure(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration>
            <notations><ornaments>
                <delayed-inverted-turn placement="below"/>
                <accidental-mark placement="above">flat</accidental-mark>
                <accidental-mark placement="below">sharp</accidental-mark>
                <trill-mark/><accidental-mark>natural</accidental-mark>
            </ornaments></notations>
        </note></measure>"#,
    )
    .unwrap();
    let StreamElement::Note(note) = &measure.items[0].element else {
        panic!("expected a note");
    };
    let [Expression::Ornament(turn), Expression::Ornament(trill)] = note.expressions() else {
        panic!("expected a turn and a trill");
    };
    assert_eq!(turn.kind(), OrnamentKind::InvertedTurn);
    assert_eq!(turn.delay(), OrnamentDelay::Default);
    assert_eq!(turn.placement(), Some("below"));
    assert_eq!(turn.upper_accidental().unwrap().alter(), -1.0);
    assert_eq!(turn.lower_accidental().unwrap().alter(), 1.0);
    assert_eq!(trill.kind(), OrnamentKind::Trill);
    assert_eq!(trill.accidental().unwrap().alter(), 0.0);
    assert_eq!(trill.accidental().unwrap().display_status(), Some(true));
}

#[test]
fn printed_metronome_and_sound_tempo_create_one_dotted_mark() {
    let measure = parse_measure(
        r#"<measure><direction placement="above">
        <direction-type><metronome parentheses="yes">
            <beat-unit>quarter</beat-unit><beat-unit-dot/><per-minute>80</per-minute>
        </metronome></direction-type><sound tempo="120"/>
    </direction></measure>"#,
    )
    .unwrap();
    let [
        Item {
            element: StreamElement::MetronomeMark(mark),
            ..
        },
    ] = measure.items.as_slice()
    else {
        panic!("expected exactly one tempo mark");
    };
    assert_eq!(mark.number(), Some(80.0));
    assert_eq!(mark.quarter_bpm(), Some(120.0));
    assert_eq!(mark.placement(), Some(Placement::Above));
    assert!(mark.parentheses());
}

#[test]
fn sound_only_tempo_is_unprinted_and_zero_tempo_is_ignored() {
    let measure =
        parse_measure(r#"<measure><sound tempo="0"/><sound tempo="72"/></measure>"#).unwrap();
    let [
        Item {
            element: StreamElement::MetronomeMark(mark),
            ..
        },
    ] = measure.items.as_slice()
    else {
        panic!("expected a single sounding tempo");
    };
    assert_eq!(mark.number(), None);
    assert_eq!(mark.sounding_quarter_bpm(), Some(72.0));
}

#[test]
fn metronome_reads_two_units_as_a_modulation_and_rejects_a_leading_dot() {
    let xml = Xml::parse(
        "<metronome><beat-unit>quarter</beat-unit><beat-unit>eighth</beat-unit>
        <beat-unit-dot/></metronome>",
    )
    .unwrap();
    let StreamElement::MetricModulation(change) = metronome(&xml, None).unwrap() else {
        panic!("expected a metric modulation");
    };
    assert_eq!(change.old_referent().unwrap().quarter_length(), 1.0);
    assert_eq!(change.new_referent().unwrap().quarter_length(), 0.75);
    assert_eq!(change.number(), None);
    let invalid = Xml::parse("<metronome><beat-unit-dot/></metronome>").unwrap();
    assert!(matches!(metronome(&invalid, None), Err(Error::MusicXml(_))));
}

#[test]
fn dynamic_offsets_are_relative_to_the_cursor_and_do_not_advance_it() {
    let measure = parse_measure(
        r#"<measure><attributes><divisions>4</divisions></attributes>
        <note><rest/><duration>4</duration></note>
        <direction placement="below"><direction-type><dynamics><sfz/></dynamics></direction-type>
            <offset>-2</offset><staff>2</staff></direction>
        <note><rest/><duration>4</duration></note>
    </measure>"#,
    )
    .unwrap();
    let item = &measure.items[1];
    let StreamElement::Dynamic(mark) = &item.element else {
        panic!("expected a dynamic");
    };
    assert_eq!((item.offset, item.staff), (0.5, 2));
    assert_eq!(mark.value(), "sfz");
    assert_eq!(mark.placement(), Some(Placement::Below));
    assert_eq!(measure.items[2].offset, 1.0);
}

#[test]
fn navigation_words_are_distinct_from_playing_instructions() {
    let measure = parse_measure(
        r#"<measure><direction placement="above"><direction-type>
        <words>D.S. al Fine</words><words>dolce</words>
    </direction-type></direction></measure>"#,
    )
    .unwrap();
    let StreamElement::RepeatExpression(jump) = &measure.items[0].element else {
        panic!("expected a jump");
    };
    assert_eq!(jump.kind(), RepeatExpressionKind::DalSegnoAlFine);
    assert_eq!(jump.text(), "D.S. al Fine");
    let StreamElement::TextExpression(words) = &measure.items[1].element else {
        panic!("expected text");
    };
    assert_eq!(words.content(), "dolce");
    assert_eq!(words.placement(), Some(Placement::Above));
}

#[test]
fn pedal_change_is_a_bounce_inside_the_same_sustain_span() {
    let (measure, spans) = parse_measure_with_spanners(
        r#"<measure>
        <attributes><divisions>1</divisions></attributes>
        <direction><direction-type><pedal type="start" line="yes"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><pedal type="change"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><pedal type="stop"/></direction-type></direction>
    </measure>"#,
    )
    .unwrap();
    let [start, first, change, last, stop] = measure.items.as_slice() else {
        panic!("expected two notes and three pedal events");
    };
    assert!(matches!(
        start.element,
        StreamElement::PedalBoundary(PedalBoundary::Start)
    ));
    assert!(
        matches!(&change.element, StreamElement::PedalObject(p) if p.kind()==PedalObjectKind::Bounce)
    );
    assert!(matches!(
        stop.element,
        StreamElement::PedalBoundary(PedalBoundary::Stop)
    ));
    assert_eq!((start.offset, change.offset, stop.offset), (0.0, 1.0, 2.0));
    let [span] = spans.as_slice() else {
        panic!("expected a single pedal span");
    };
    assert!(span.complete);
    assert_eq!(span.pedal.form, Some(PedalForm::Line));
    assert_eq!(
        span.uids,
        [first.uid.unwrap(), change.uid.unwrap(), last.uid.unwrap()]
    );
}

#[test]
fn crescendo_connects_the_next_attack_to_the_last_note_before_stop() {
    let (measure, spans) = parse_measure_with_spanners(
        r#"<measure>
        <attributes><divisions>1</divisions></attributes>
        <direction><direction-type><wedge type="crescendo" number="2"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><wedge type="stop" number="2"/></direction-type></direction>
        <note><rest/><duration>1</duration></note>
    </measure>"#,
    )
    .unwrap();
    let [span] = spans.as_slice() else {
        panic!("expected one wedge");
    };
    assert_eq!(span.kind, SpannerKind::Crescendo);
    assert!(span.complete);
    assert_eq!(
        span.uids,
        [measure.items[0].uid.unwrap(), measure.items[1].uid.unwrap()]
    );
}

#[test]
fn printed_tuplet_boundaries_do_not_apply_the_ratio_twice() {
    let mut xml = String::from("<measure><attributes><divisions>3</divisions></attributes>");
    for mark in [
        r#"<tuplet type="start" bracket="yes" placement="above"/>"#,
        "",
        r#"<tuplet type="stop"/>"#,
    ] {
        xml.push_str(&format!(
            "<note><pitch><step>A</step><octave>4</octave></pitch>
            <duration>1</duration><type>eighth</type><time-modification>
            <actual-notes>3</actual-notes><normal-notes>2</normal-notes>
            </time-modification><notations>{mark}</notations></note>"
        ));
    }
    xml.push_str("</measure>");
    let measure = parse_measure(&xml).unwrap();
    assert_eq!(measure.highest_time(), 1.0);
    assert_eq!(measure.items.len(), 3);
    let expected = [Some(TupletType::Start), None, Some(TupletType::Stop)];
    for (item, boundary) in measure.items.iter().zip(expected) {
        let duration = item.element.duration().unwrap();
        let tuplets = duration.tuplets();
        assert_eq!(tuplets.len(), 1);
        let tuplet = tuplets[0];
        assert_eq!(tuplet.tuplet_type(), boundary);
        assert_eq!((tuplet.tuplet_actual().0, tuplet.tuplet_normal().0), (3, 2));
        assert_eq!(tuplet.placement(), Some(Placement::Above));
        assert_eq!(tuplet.bracket(), TupletBracket::Bracket);
        assert_eq!(duration.quarter_length(), 1.0 / 3.0);
    }
}

#[test]
fn a_mid_measure_clef_change_keeps_the_staff_and_beat() {
    let measure = parse_measure(r#"<measure>
        <attributes><divisions>2</divisions><staves>2</staves></attributes>
        <note><rest/><duration>3</duration><staff>2</staff></note>
        <attributes><clef number="2"><sign>G</sign><clef-octave-change>-1</clef-octave-change></clef></attributes>
    </measure>"#).unwrap();
    let item = measure.items.last().unwrap();
    let StreamElement::Clef(clef) = &item.element else {
        panic!("expected a clef");
    };
    assert_eq!((item.staff, item.offset), (2, 1.5));
    assert_eq!(clef.kind(), crate::clef::ClefKind::Treble8vbClef);
}

#[test]
fn repeat_counts_belong_only_to_backward_barlines() {
    let bar = |direction: &str| {
        let xml = Xml::parse(&format!(
            r#"<barline><repeat direction="{direction}" times="3"/></barline>"#
        ))
        .unwrap();
        barline_of(&xml)
    };
    let start = bar("forward").unwrap();
    assert_eq!(start.repeat_direction(), Some(RepeatDirection::Start));
    assert_eq!(start.repeat_times(), None);
    let end = bar("backward").unwrap();
    assert_eq!(end.repeat_direction(), Some(RepeatDirection::End));
    assert_eq!(end.repeat_times(), Some(3));
    assert!(bar("unknown").is_err());
}

#[test]
fn named_verses_keep_elisions_and_independent_syllables() {
    let xml = Xml::parse(
        r#"<note>
        <lyric number="verse"><syllabic>end</syllabic><text>to</text><elision>‿</elision>
        <syllabic>begin</syllabic><text>il</text></lyric>
        <lyric print-object="no"><text>啊</text></lyric></note>"#,
    )
    .unwrap();
    let verses = lyrics_from(xml.find_all("lyric")).unwrap();
    assert_eq!(verses[0].number(), 1);
    assert_eq!(verses[0].identifier(), "verse");
    assert_eq!(verses[0].text(), "to‿il");
    assert_eq!(verses[0].components()[0].syllabic(), Syllabic::End);
    assert_eq!(verses[0].components()[1].syllabic(), Syllabic::Begin);
    assert_eq!(verses[1].number(), 2);
    assert!(verses[1].is_hidden());
}

#[test]
fn accent_direction_and_fingering_substitution_keep_their_distinct_attributes() {
    let accent = Xml::parse(r#"<strong-accent type="down" placement="above"/>"#).unwrap();
    let mark = articulation_of(&accent).unwrap();
    assert_eq!(mark.point_direction(), Some("down"));
    assert_eq!(mark.placement(), Some("above"));
    let xml = Xml::parse(r#"<fingering substitution="yes" alternate="no">3</fingering>"#).unwrap();
    let finger = technical_of(&xml, 4.0).unwrap();
    assert_eq!(finger.finger(), Some(&Finger::Number(3)));
    assert!(finger.substitution());
    assert!(!finger.alternate());
}

#[test]
fn guitar_bend_keeps_fractional_semitones_and_converts_release_ticks() {
    let xml =
        Xml::parse(r#"<bend><bend-alter>1.5</bend-alter><pre-bend/><release offset="3"/></bend>"#)
            .unwrap();
    let bend = technical_of(&xml, 12.0).unwrap();
    assert_eq!(bend.bend_alter().unwrap().semitones, 1.5);
    assert!(bend.pre_bend());
    assert_eq!(bend.release(), Some(0.25));
}

#[test]
fn splitting_piano_staves_shares_meter_but_keeps_voices_and_clefs_separate() {
    let score = from_musicxml_for_lilypond(r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes>
            <divisions>4</divisions><time><beats>2</beats><beat-type>4</beat-type></time><staves>2</staves>
            <clef number="1"><sign>G</sign><line>2</line></clef>
            <clef number="2"><sign>F</sign><line>4</line></clef>
        </attributes>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>8</duration><voice>1</voice><staff>1</staff></note>
        <backup><duration>8</duration></backup>
        <note><pitch><step>C</step><octave>3</octave></pitch><duration>8</duration><voice>2</voice><staff>2</staff></note>
        </measure></part></score-partwise>"#).unwrap();
    let staves = score.parts();
    assert_eq!(staves.len(), 2);
    assert_eq!(score.staff_groups()[0].parts(), [0, 1]);
    assert_eq!(score.staff_groups()[0].symbol(), Some("brace"));
    for (staff, voice, pitch, sign) in [(staves[0], "1", "E5", "G"), (staves[1], "2", "C3", "F")] {
        assert_eq!(staff.kind(), StreamKind::PartStaff);
        assert_eq!(
            staff
                .leaves()
                .into_iter()
                .find_map(|(offset, el)| match el {
                    StreamElement::TimeSignature(meter) if offset == 0.0 =>
                        Some(meter.ratio_string()),
                    _ => None,
                })
                .unwrap(),
            "2/4"
        );
        let voices = staff.measures()[0].voices();
        assert_eq!(voices.len(), 1);
        assert_eq!(voices[0].id(), Some(voice));
        assert_eq!(
            staff
                .leaves()
                .into_iter()
                .filter_map(|(_, el)| match el {
                    StreamElement::Note(note) => Some(note.pitch().name_with_octave()),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            [pitch]
        );
        let clefs: Vec<_> = staff
            .leaves()
            .into_iter()
            .filter_map(|(_, el)| match el {
                StreamElement::Clef(clef) => clef.sign(),
                _ => None,
            })
            .collect();
        assert_eq!(clefs, [sign]);
    }
}

#[test]
fn shared_divisions_keep_parts_in_sync_when_the_second_omits_the_unit() {
    let score = from_musicxml_for_lilypond(r#"<score-partwise><part-list>
        <score-part id="P1"><part-name>Violin</part-name></score-part>
        <score-part id="P2"><part-name>Viola</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>12</divisions></attributes>
        <note><pitch><step>A</step><octave>4</octave></pitch><duration>18</duration></note></measure></part>
        <part id="P2"><measure number="1">
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>18</duration></note></measure></part>
    </score-partwise>"#).unwrap();
    let lengths: Vec<_> = score
        .parts()
        .iter()
        .map(|part| {
            part.leaves()
                .into_iter()
                .find(|(_, el)| matches!(el, StreamElement::Note(_)))
                .unwrap()
                .1
                .quarter_length()
        })
        .collect();
    assert_eq!(lengths, [1.5, 1.5]);
}

#[test]
fn print_and_staff_details_at_the_same_offset_merge_on_the_numbered_staff() {
    let measure = parse_measure(
        r#"<measure><print new-page="yes" page-number="3">
        <staff-layout number="2"><staff-distance>72.5</staff-distance></staff-layout>
        <measure-numbering>system</measure-numbering></print>
        <attributes><staff-details number="2" print-object="no">
            <staff-type>ossia</staff-type><staff-lines>1</staff-lines><staff-size>75</staff-size>
        </staff-details></attributes></measure>"#,
    )
    .unwrap();
    assert_eq!(measure.measure_numbering.as_deref(), Some("system"));
    assert_eq!(measure.items.len(), 2);
    let StreamElement::Layout(Layout::Page(page)) = &measure.items[0].element else {
        panic!("expected page break");
    };
    assert_eq!(page.page_number, Some(3));
    assert_eq!(page.is_new, Some(true));
    let StreamElement::Layout(Layout::Staff(staff)) = &measure.items[1].element else {
        panic!("expected staff layout");
    };
    assert_eq!(staff.staff_number, Some(2));
    assert_eq!(staff.distance.unwrap().value(), 72.5);
    assert_eq!(staff.staff_lines, Some(1));
    assert_eq!(staff.hidden, Some(true));
    assert_eq!(staff.staff_size, Some(75.0));
    assert_eq!(staff.staff_type, StaffType::Ossia);
}

#[test]
fn score_defaults_keep_page_and_system_distances_in_the_declared_scale() {
    let xml = Xml::parse(
        r#"<defaults>
        <scaling><millimeters>7</millimeters><tenths>40</tenths></scaling>
        <page-layout><page-width>1200</page-width><page-height>1600</page-height>
            <page-margins type="both"><left-margin>60</left-margin></page-margins>
        </page-layout>
        <system-layout><system-distance>100</system-distance>
            <top-system-distance>80</top-system-distance></system-layout>
    </defaults>"#,
    )
    .unwrap();
    let layout = score_layout(&xml);
    let page = layout.page_layout.as_ref().unwrap();
    assert_eq!(page.page_width.unwrap().value(), 1200.0);
    assert_eq!(layout.scaling_millimeters.unwrap().value(), 7.0);
    assert_eq!(layout.scaling_tenths.unwrap().value(), 40.0);
    assert_eq!(page.left_margin.unwrap().value(), 60.0);
    let system = layout.system_layout.unwrap();
    assert_eq!(system.distance.unwrap().value(), 100.0);
    assert_eq!(system.top_distance.unwrap().value(), 80.0);
}

#[test]
fn metadata_deduplicates_the_movement_title_and_keeps_contributor_roles() {
    let root = Xml::parse(r#"<score-partwise>
        <work><work-title>Prelude</work-title></work><movement-title>Prelude</movement-title>
        <identification><creator type="composer">A</creator><creator type="copyist">B</creator>
        <rights>Public domain</rights><encoding><software>Finale</software></encoding></identification>
    </score-partwise>"#).unwrap();
    let mut importer = Importer::default();
    let metadata = importer.metadata(&root);
    assert!(metadata.get("title").is_empty());
    assert_eq!(
        metadata.title_text("movementName").as_deref(),
        Some("Prelude")
    );
    assert_eq!(
        metadata.get("composer").first().map(MetadataValue::text),
        Some("A")
    );
    assert_eq!(metadata.get("otherContributor")[0].role(), Some("copyist"));
    assert_eq!(
        metadata.get("copyright").first().map(MetadataValue::text),
        Some("Public domain")
    );
    assert!(importer.finale);
}

#[test]
fn score_defaults_keep_font_fallbacks_lyric_languages_and_typed_appearance() {
    let score = from_musicxml_for_lilypond(
        r#"<score-partwise><defaults>
        <appearance>
            <line-width type="stem">1.25</line-width>
            <note-size type="cue">75</note-size>
            <other-appearance type="custom">007</other-appearance>
        </appearance>
        <word-font font-family="Serif,  Times" font-size="medium" font-style="italic"/>
        <lyric-font name="verse" font-weight="bold" font-size="11"/>
        <lyric-language name="verse" xml:lang="fr"/>
        <lyric-language/>
    </defaults></score-partwise>"#,
    )
    .unwrap();
    let style = score.stream_style().unwrap();

    assert_eq!(
        style.line_widths,
        [("stem".into(), StyleValue::Decimal(1.25))]
    );
    assert_eq!(style.note_sizes, [("cue".into(), StyleValue::Whole(75))]);
    assert_eq!(
        style.other_appearances,
        [("custom".into(), StyleValue::Text("007".into()))]
    );
    let words = style.word_font.as_ref().unwrap();
    assert_eq!(words.font_family.as_ref().unwrap(), &["Serif", "Times"]);
    assert_eq!(words.font_size, Some(StyleValue::Text("medium".into())));
    assert_eq!(words.font_style(), Some("italic"));
    let (name, font) = &style.lyric_fonts[0];
    assert_eq!(name.as_deref(), Some("verse"));
    assert_eq!(font.as_ref().unwrap().font_weight(), Some("bold"));
    assert_eq!(
        style.lyric_languages,
        [
            (Some("verse".into()), Some("fr".into())),
            (None, Some("en".into()))
        ]
    );
}

#[test]
fn multiline_credit_uses_the_first_lines_position_and_alignment() {
    let credit = Xml::parse(r#"<credit page="2">
        <credit-words default-x="12.5" halign="center" valign="top" justify="left">Title</credit-words>
        <credit-words/>
        <credit-words default-x="99" halign="right">Subtitle</credit-words>
    </credit>"#).unwrap();
    let text = text_box(&credit).unwrap();
    assert_eq!(text.page, 2);
    assert_eq!(text.content, "Title\nSubtitle");
    assert_eq!(text.style.absolute_x, Some(StyleValue::Decimal(12.5)));
    assert_eq!(text.style.absolute_y, Some(StyleValue::Whole(500)));
    assert_eq!(text.style.align_horizontal(), Some("center"));
    assert_eq!(text.style.align_vertical(), Some("top"));
    assert_eq!(text.style.justify(), Some("left"));
}

#[test]
fn invalid_credit_page_or_alignment_is_reported_to_the_importer() {
    for credit in [
        r#"<credit page="bad"/>"#,
        r#"<credit><credit-words halign="top">Title</credit-words></credit>"#,
    ] {
        let xml = format!("<score-partwise>{credit}</score-partwise>");
        assert!(from_musicxml_for_lilypond(&xml).is_err(), "{credit}");
    }
}

#[test]
fn score_instrument_refines_the_default_piano_and_keeps_the_midi_channel() {
    let part = Xml::parse(r#"<score-part id="P1">
        <score-instrument id="I1"><instrument-name>Flute</instrument-name>
        <instrument-abbreviation>Fl.</instrument-abbreviation>
        <instrument-sound>wind.flutes.flute</instrument-sound></score-instrument>
        <midi-instrument id="I1"><midi-channel>3</midi-channel><midi-program>1</midi-program></midi-instrument>
    </score-part>"#).unwrap();
    let mut warnings = Vec::new();
    let instrument = default_instrument(&part, &mut warnings);
    assert!(warnings.is_empty());
    assert_eq!(instrument.kind(), "Flute");
    assert_eq!(instrument.midi_channel(), Some(2));
    assert_eq!(instrument.midi_program(), Some(73));
    assert_eq!(instrument.abbreviation(), Some("Fl."));
    assert_eq!(instrument.sound(), Some("wind.flutes.flute"));
}

#[test]
fn unpitched_midi_keys_override_the_program_and_warn_only_for_unknown_drums() {
    for (key, expected, warnings) in [(39, "SnareDrum", 0), (23, "UnpitchedPercussion", 1)] {
        let part = Xml::parse(&format!(
            r#"<score-part id="P1">
            <midi-instrument id="I1"><midi-program>1</midi-program>
            <midi-unpitched>{key}</midi-unpitched></midi-instrument>
        </score-part>"#
        ))
        .unwrap();
        let mut diagnostics = Vec::new();
        let drum = default_instrument(&part, &mut diagnostics);
        assert_eq!(drum.kind(), expected);
        assert_eq!(drum.percussion_pitch(), Some(key - 1));
        assert_eq!(diagnostics.len(), warnings);
    }
}

#[test]
fn barlines_keep_mid_measure_marks_separate_from_the_final_bar() {
    let measure = parse_measure(
        r#"<measure>
        <attributes><divisions>1</divisions></attributes>
        <barline location="left"><segno/><repeat direction="forward"/></barline>
        <note><rest/><duration>1</duration></note>
        <barline location="middle"><bar-style>light-light</bar-style></barline>
        <note><rest/><duration>1</duration></note>
        <barline><bar-style>light-heavy</bar-style><coda/></barline>
    </measure>"#,
    )
    .unwrap();
    assert_eq!(
        measure.left.unwrap().repeat_direction(),
        Some(RepeatDirection::Start)
    );
    assert_eq!(measure.right.unwrap().bar_type(), BarlineType::Final);
    let [start, _, middle, _, end] = measure.items.as_slice() else {
        panic!("expected three marks and two rests")
    };
    assert_eq!((start.offset, middle.offset, end.offset), (0.0, 1.0, 2.0));
    assert!(
        matches!(&start.element, StreamElement::RepeatExpression(mark) if mark.kind() == RepeatExpressionKind::Segno)
    );
    assert!(
        matches!(&middle.element, StreamElement::Barline(bar) if bar.bar_type() == BarlineType::Double)
    );
    assert!(
        matches!(&end.element, StreamElement::RepeatExpression(mark) if mark.kind() == RepeatExpressionKind::Coda)
    );
}

#[test]
fn ending_ranges_span_measures_and_printed_numbers_override_attributes() {
    let score = from_musicxml_for_lilypond(r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
        <part id="P1">
        <measure number="1"><attributes><divisions>1</divisions></attributes>
            <barline location="left"><ending type="start" number="1-3"/></barline>
            <note><rest/><duration>4</duration></note></measure>
        <measure number="2"><note><rest/><duration>4</duration></note>
            <barline><ending type="stop" number="1-3"/><repeat direction="backward"/></barline></measure>
        <measure number="3"><barline location="left"><ending type="start" number="1">4.</ending></barline>
            <note><rest/><duration>4</duration></note>
            <barline><ending type="discontinue" number="4"/></barline></measure>
        </part></score-partwise>"#).unwrap();
    let measures = score.parts()[0].measures();
    assert_eq!(measures.len(), 3);
    for (measure, (numbers, starts, stops)) in measures.iter().zip([
        (&[1, 2, 3][..], true, false),
        (&[1, 2, 3][..], false, true),
        (&[4][..], true, true),
    ]) {
        let ending = measure.ending().unwrap();
        assert_eq!(ending.numbers(), numbers);
        assert_eq!((ending.starts(), ending.stops()), (starts, stops));
    }
}

#[test]
fn bracket_and_dashes_close_by_number_when_their_spans_overlap() {
    let (measure, spans) = parse_measure_with_spanners(r#"<measure>
        <attributes><divisions>1</divisions></attributes>
        <direction><direction-type><bracket number="1" type="start" line-end="up" end-length="4"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><dashes number="2" type="start"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><bracket number="1" type="stop" line-end="arrow" end-length="6"/></direction-type></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><dashes number="2" type="stop"/></direction-type></direction>
    </measure>"#).unwrap();
    let [bracket, dashes] = spans.as_slice() else {
        panic!("expected bracket and dashes")
    };
    let ids: Vec<_> = measure.items.iter().map(|item| item.uid.unwrap()).collect();
    assert!(bracket.complete && dashes.complete);
    assert_eq!(bracket.uids, ids[..2]);
    assert_eq!(dashes.uids, ids[1..]);
    assert_eq!(
        (bracket.ends.start, bracket.ends.end),
        (LineEnd::Up, LineEnd::Arrow)
    );
    assert_eq!(
        (bracket.ends.start_height, bracket.ends.end_height),
        (Some(4.0), Some(6.0))
    );
    assert_eq!(dashes.line_type.as_deref(), Some("dashed"));
    assert_eq!(
        (dashes.ends.start, dashes.ends.end),
        (LineEnd::None, LineEnd::None)
    );
}

#[test]
fn conflicting_divisions_do_not_supply_a_unit_to_an_undeclared_part() {
    let score = from_musicxml_for_lilypond(r#"<score-partwise><part-list>
        <score-part id="P1"><part-name>Violin</part-name></score-part>
        <score-part id="P2"><part-name>Viola</part-name></score-part>
        <score-part id="P3"><part-name>Cello</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>12</divisions></attributes>
        <note><rest/><duration>12</duration></note></measure></part>
        <part id="P2"><measure number="1"><attributes><divisions>24</divisions></attributes>
        <note><rest/><duration>12</duration></note></measure></part>
        <part id="P3"><measure number="1">
        <note><pitch><step>C</step><octave>3</octave></pitch><duration>10080</duration></note></measure></part>
    </score-partwise>"#).unwrap();
    let lengths: Vec<_> = score
        .parts()
        .iter()
        .map(|part| {
            part.leaves()
                .into_iter()
                .find(|(_, el)| matches!(el, StreamElement::Rest(_) | StreamElement::Note(_)))
                .unwrap()
                .1
                .quarter_length()
        })
        .collect();
    assert_eq!(lengths, [1.0, 0.5, 1.0]);
}

#[test]
fn harmony_frame_orders_strings_low_to_high_and_keeps_fingers_and_barres() {
    let measure = parse_measure(r#"<measure><harmony><root><root-step>F</root-step></root>
        <kind>major</kind><frame><frame-strings>4</frame-strings>
        <frame-note><string>1</string><fret>1</fret><barre type="stop"/></frame-note>
        <frame-note><string>4</string><fret>1</fret><fingering>1</fingering><barre type="start"/></frame-note>
        <frame-note><string>2</string><fret>0</fret></frame-note>
        </frame></harmony></measure>"#).unwrap();
    let StreamElement::ChordSymbol(symbol) = &measure.items[0].element else {
        panic!("expected a chord symbol");
    };
    assert_eq!(symbol.frame(), Some("1-1-(;x;o;1-);"));
}

#[test]
fn suppressed_fret_diagrams_skip_validation_of_hidden_strings() {
    let xml = r#"<measure><harmony print-frame="no"><kind>none</kind>
        <frame><frame-strings>6</frame-strings>
        <frame-note><string>7</string><fret>3</fret></frame-note>
        </frame></harmony></measure>"#;
    let measure = parse_measure(xml).unwrap();
    let StreamElement::ChordSymbol(symbol) = &measure.items[0].element else {
        panic!("expected a chord symbol");
    };
    assert!(symbol.is_no_chord());
    assert!(symbol.frame().is_none());
    let visible = xml.replace(r#"print-frame="no""#, r#"print-frame="yes""#);
    assert!(
        matches!(parse_measure(&visible), Err(error) if error.to_string().contains("invalid frame string"))
    );
}

#[test]
fn tremolo_and_trill_spanners_map_the_same_attacks_to_their_final_positions() {
    let (measure, spans) = parse_measure_with_spanners(r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><ornaments><tremolo type="start">2</tremolo><wavy-line type="start"/></ornaments></notations></note>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration>
        <notations><ornaments><tremolo type="stop">2</tremolo><wavy-line type="stop"/></ornaments></notations></note>
    </measure>"#).unwrap();
    assert_eq!(spans.len(), 2);
    for kind in [SpannerKind::TremoloSpanner, SpannerKind::TrillExtension] {
        let span = spans.iter().find(|span| span.kind == kind).unwrap();
        assert!(span.complete);
        if kind == SpannerKind::TremoloSpanner {
            assert_eq!(span.marks, 2);
        }
        let finished = span.finish(&|uid| {
            measure
                .items
                .iter()
                .position(|item| item.uid == Some(uid))
                .map(|i| i + 3)
        });
        assert_eq!(finished.kind(), kind);
        assert_eq!(finished.spanned(), [Some(3), Some(4)]);
    }
}
