use super::*;

fn from_musicxml_for_lilypond(xml: &str) -> Result<Stream> {
    read_score(xml).map(|(score, _)| score)
}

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
    let (relation, alternate) = meter.alternate.unwrap();
    assert_eq!(relation, crate::meter::TimeRelation::Parentheses);
    assert_eq!(alternate.ratio_string(), "7/8");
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
    assert_eq!(mark.referent().quarter_length(), 1.5);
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
    assert_eq!(mark.number_sounding(), Some(72.0));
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
    assert_eq!(change.units().0.quarter_length(), 1.0);
    assert_eq!(change.units().1.quarter_length(), 0.75);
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
    assert_eq!(
        span.finish(&Some).pedal().unwrap().form,
        Some(PedalForm::Line)
    );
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
        <direction><direction-type><wedge type="crescendo" number="2" placement="above"/></direction-type></direction>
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
    let wedge = span.finish(&|uid| measure.items.iter().position(|item| item.uid == Some(uid)));
    assert_eq!(wedge.kind(), SpannerKind::Crescendo);
    assert_eq!(wedge.hairpin().unwrap().spread, 15.0);
    assert_eq!(wedge.placement(), Some(Placement::Above));
    assert_eq!(wedge.spanned(), &[Some(0), Some(1)]);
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
    let extension = Xml::parse("<lyric><extend/></lyric>").unwrap();
    assert_eq!(lyric_of(&extension).unwrap(), Lyric::unsung());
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
        Xml::parse(r#"<bend><bend-alter>1.5</bend-alter><pre-bend/><release offset="3"/><with-bar>dip</with-bar></bend>"#)
            .unwrap();
    let bend = technical_of(&xml, 12.0).unwrap();
    assert_eq!(bend.bend_alter().unwrap().semitones, 1.5);
    assert!(bend.pre_bend());
    assert_eq!(bend.release(), Some(0.25));
    assert_eq!(bend.with_bar(), Some("dip"));
    let plain = Xml::parse("<bend><bend-alter>1</bend-alter></bend>").unwrap();
    assert_eq!(technical_of(&plain, 12.0).unwrap().release(), None);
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
    use crate::clef::ClefKind;
    for (staff, voice, pitch, kind) in [
        (staves[0], "1", "E5", ClefKind::TrebleClef),
        (staves[1], "2", "C3", ClefKind::BassClef),
    ] {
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
                StreamElement::Clef(clef) => Some(clef.kind()),
                _ => None,
            })
            .collect();
        assert_eq!(clefs, [kind]);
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
        <music-font font-family="Bravura"/>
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
    assert_eq!(
        style
            .music_font
            .as_ref()
            .unwrap()
            .font_family
            .as_ref()
            .unwrap(),
        &["Bravura"]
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
        <credit-words default-x="12.5" default-y="421" halign="center" valign="top" justify="left">Title</credit-words>
        <credit-words/>
        <credit-words default-x="99" halign="right">Subtitle</credit-words>
    </credit>"#).unwrap();
    let text = text_box(&credit).unwrap();
    assert_eq!(text.page, 2);
    assert_eq!(text.content, "Title\nSubtitle");
    assert_eq!(text.style.absolute_x, Some(StyleValue::Decimal(12.5)));
    assert_eq!(text.style.absolute_y, Some(StyleValue::Whole(421)));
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
        <direction><direction-type><bracket number="1" type="start" line-type="dotted" line-end="up" end-length="4"/></direction-type></direction>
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
    assert_eq!(bracket.finish(&Some).line_type(), Some("dotted"));
    assert_eq!(dashes.finish(&Some).line_type(), Some("dashed"));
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
        <notations><ornaments><tremolo type="start">2</tremolo><wavy-line type="start" placement="below"/></ornaments></notations></note>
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
        if kind == SpannerKind::TrillExtension {
            assert_eq!(finished.placement(), Some(Placement::Below));
        }
        assert_eq!(finished.spanned(), [Some(3), Some(4)]);
    }
}

fn read_part(measures: &str) -> Stream {
    from_musicxml_for_lilypond(&format!(
        r#"<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name>
        </score-part></part-list><part id="P1">{measures}</part></score-partwise>"#
    ))
    .unwrap()
}

#[test]
fn numbered_part_groups_expand_split_staves_and_close_independently() {
    let score = from_musicxml_for_lilypond(r#"<score-partwise><part-list>
        <part-group type="start" number="1"><group-name>Ensemble</group-name>
            <group-symbol default-x="-10">bracket</group-symbol><group-barline>Mensurstrich</group-barline></part-group>
        <part-group type="start" number="2"><group-barline>no</group-barline></part-group>
        <score-part id="P1"><part-name>Piano</part-name></score-part>
        <part-group type="stop" number="2"/>
        <score-part id="P2"><part-name>Flute</part-name></score-part>
        <part-group type="stop" number="1"/>
        <score-part id="P3"><part-name>Violin</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions><staves>2</staves></attributes>
            <note><rest/><duration>4</duration><staff>1</staff></note><backup><duration>4</duration></backup>
            <note><rest/><duration>4</duration><staff>2</staff></note></measure></part>
        <part id="P2"><measure number="1"/></part><part id="P3"><measure number="1"/></part>
    </score-partwise>"#).unwrap();
    assert_eq!(score.parts().len(), 4);
    let [piano, outer, inner] = score.staff_groups() else {
        panic!("expected automatic and explicit groups")
    };
    assert_eq!(piano.parts(), [0, 1]);
    assert_eq!(outer.parts(), [0, 1, 2]);
    assert_eq!(outer.symbol(), Some("bracket"));
    assert_eq!(outer.bar_together(), Some(BarTogether::Mensurstrich));
    assert_eq!(inner.parts(), [0, 1]);
    assert_eq!(inner.symbol(), Some("brace"));
    assert_eq!(inner.bar_together(), Some(BarTogether::No));
}

#[test]
fn missing_part_id_uses_the_first_declaration_and_unknown_ids_are_skipped() {
    let score = from_musicxml_for_lilypond(r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Oboe</part-name></score-part></part-list>
        <part id="missing"><measure number="1"/></part>
        <part><measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>4</duration></note></measure></part>
    </score-partwise>"#).unwrap();
    let parts = score.parts();
    assert_eq!(parts.len(), 1);
    assert!(
        parts[0].leaves().iter().any(
            |(_, el)| matches!(el, StreamElement::Note(n) if n.pitch().name_with_octave()=="D4")
        )
    );
}

#[test]
fn repeated_transpositions_do_not_create_an_extra_instrument_change() {
    let score = read_part(
        r#"
        <measure number="1"><attributes><divisions>1</divisions>
        <transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose></attributes>
        <note><rest/><duration>4</duration></note></measure>
        <measure number="2"><attributes>
        <transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose></attributes>
        <note><rest/><duration>4</duration></note></measure>
        <measure number="3"><attributes>
        <transpose><diatonic>-4</diatonic><chromatic>-7</chromatic></transpose></attributes>
        <note><rest/><duration>4</duration></note></measure>"#,
    );
    let changes: Vec<_> = score
        .leaves()
        .into_iter()
        .filter_map(|(at, el)| match el {
            StreamElement::Instrument(instrument) => {
                Some((at, instrument.transposition()?.directed_name()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        changes,
        [(0.0, "M-2".to_string()), (8.0, "P-5".to_string())]
    );
}

#[test]
fn multi_measure_rest_spans_only_the_requested_bars_in_three_four() {
    let score = read_part(
        r#"
        <measure number="1"><attributes><divisions>1</divisions>
        <time><beats>3</beats><beat-type>4</beat-type></time>
        <measure-style><multiple-rest use-symbols="yes">2</multiple-rest></measure-style></attributes>
        <note><rest measure="yes"/><duration>4</duration><type>whole</type></note></measure>
        <measure number="2"><note><rest measure="yes"/><duration>3</duration></note></measure>
        <measure number="3"/>"#,
    );
    let leaves = score.leaves();
    let rests: Vec<_> = leaves
        .iter()
        .enumerate()
        .filter_map(|(i, (at, el))| match el {
            StreamElement::Rest(rest) => Some((Some(i), *at, rest.duration().quarter_length())),
            _ => None,
        })
        .collect();
    assert_eq!(
        rests.iter().map(|r| (r.1, r.2)).collect::<Vec<_>>(),
        [(0.0, 3.0), (3.0, 3.0), (6.0, 3.0)]
    );
    let span = score
        .spanners()
        .iter()
        .find(|s| s.kind() == SpannerKind::MultiMeasureRest)
        .unwrap();
    assert_eq!(span.spanned(), [rests[0].0, rests[1].0]);
}

#[test]
fn completed_slur_resolves_pitches_and_positions_across_measures() {
    let score = read_part(
        r#"
        <measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>4</duration>
        <notations><slur number="2" type="start" placement="below" line-type="dashed"/></notations></note></measure>
        <measure number="2"><note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration>
        <notations><slur number="2" type="stop"/></notations></note></measure>"#,
    );
    let [slur] = score.spanners() else {
        panic!("expected a single slur")
    };
    assert_eq!(slur.kind(), SpannerKind::Slur);
    assert_eq!(slur.placement(), Some(Placement::Below));
    assert_eq!(slur.line_type(), Some("dashed"));
    let (start, end) = slur.slur_pitches().unwrap();
    assert_eq!(start.name_with_octave(), "F#4");
    assert_eq!(end.name_with_octave(), "G4");
    let leaves = score.leaves();
    let offsets: Vec<_> = slur
        .spanned()
        .iter()
        .map(|i| leaves[i.unwrap()].0)
        .collect();
    assert_eq!(offsets, [0.0, 4.0]);
}

#[test]
fn arpeggios_join_simultaneous_staves_but_reused_numbers_start_new_spans() {
    let score = read_part(
        r#"<measure number="1"><attributes><divisions>1</divisions><staves>2</staves></attributes>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><staff>1</staff>
          <notations><arpeggiate number="1" direction="up"/></notations></note>
        <note><pitch><step>F</step><octave>5</octave></pitch><duration>1</duration><staff>1</staff>
          <notations><arpeggiate number="1"/></notations></note>
        <backup><duration>2</duration></backup>
        <note><pitch><step>C</step><octave>3</octave></pitch><duration>1</duration><staff>2</staff>
          <notations><arpeggiate number="1" direction="up"/></notations></note>
        <note><pitch><step>D</step><octave>3</octave></pitch><duration>1</duration><staff>2</staff>
          <notations><arpeggiate number="1"/></notations></note>
    </measure>"#,
    );
    let leaves = score.leaves();
    let groups: Vec<Vec<_>> = score
        .spanners()
        .iter()
        .filter(|s| s.kind() == SpannerKind::ArpeggioMark)
        .map(|span| {
            span.spanned()
                .iter()
                .map(|i| match leaves[i.unwrap()].1 {
                    StreamElement::Note(note) => note.pitch().name_with_octave(),
                    _ => panic!("arpeggio must point to a note"),
                })
                .collect()
        })
        .collect();
    assert_eq!(groups, [["E5", "C3"], ["F5", "D3"]]);
}

#[test]
fn slides_and_glissandi_keep_distinct_playback_and_line_types() {
    for (start, stop, slide, line) in [
        (
            r#"<slide type="start"/>"#,
            r#"<slide type="stop"/>"#,
            SlideType::Continuous,
            "solid",
        ),
        (
            r#"<glissando type="start" line-type="Wavy"/>"#,
            r#"<glissando type="stop"/>"#,
            SlideType::Chromatic,
            "wavy",
        ),
    ] {
        let (measure, spans) = parse_measure_with_spanners(&format!(r#"<measure>
            <attributes><divisions>1</divisions></attributes>
            <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><notations>{start}</notations></note>
            <note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><notations>{stop}</notations></note>
        </measure>"#)).unwrap();
        let [span] = spans.as_slice() else {
            panic!("expected a single glissando")
        };
        assert!(span.complete);
        assert_eq!(span.slide, slide);
        let finished =
            span.finish(&|uid| measure.items.iter().position(|item| item.uid == Some(uid)));
        assert_eq!(finished.kind(), SpannerKind::Glissando);
        assert_eq!(finished.spanned(), [Some(0), Some(1)]);
        assert_eq!(finished.line_type(), Some(line));
    }
}

#[test]
fn octave_lines_attach_to_attacks_and_invert_the_musicxml_direction() {
    for (direction, size, shift, side) in [
        ("down", 8, 1, Placement::Above),
        ("up", 8, -1, Placement::Below),
        ("down", 15, 2, Placement::Above),
        ("up", 15, -2, Placement::Below),
    ] {
        let (measure,spans) = parse_measure_with_spanners(&format!(r#"<measure>
            <attributes><divisions>1</divisions></attributes>
            <direction><direction-type><octave-shift type="{direction}" size="{size}" number="2"/></direction-type></direction>
            <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
            <note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration></note>
            <direction><direction-type><octave-shift type="stop" number="2"/></direction-type></direction>
            <note><rest/><duration>2</duration></note></measure>"#)).unwrap();
        let [span] = spans.as_slice() else {
            panic!("expected an octave line")
        };
        assert!(span.complete);
        assert_eq!(span.kind, SpannerKind::Ottava);
        assert_eq!(span.shift.unwrap().octaves(), shift);
        assert_eq!(span.placement, Some(side));
        assert_eq!(
            span.uids,
            [measure.items[0].uid.unwrap(), measure.items[1].uid.unwrap()]
        );
    }
}

#[test]
fn explicit_tuplet_values_keep_dots_and_only_the_remaining_time_ratio() {
    let measure = parse_measure(r#"<measure><attributes><divisions>15</divisions></attributes>
        <note><pitch><step>A</step><octave>4</octave></pitch><duration>4</duration><type>eighth</type>
        <time-modification><actual-notes>15</actual-notes><normal-notes>8</normal-notes><normal-type>eighth</normal-type></time-modification>
        <notations><tuplet type="start" number="1" show-number="both" show-type="both" line-shape="curved">
          <tuplet-actual><tuplet-number>3</tuplet-number><tuplet-type>eighth</tuplet-type><tuplet-dot/></tuplet-actual>
          <tuplet-normal><tuplet-number>2</tuplet-number><tuplet-type>eighth</tuplet-type><tuplet-dot/></tuplet-normal>
        </tuplet><tuplet type="stop" number="1"/></notations></note>
    </measure>"#).unwrap();
    let duration = measure.items[0].element.duration().unwrap();
    let tuplets = duration.tuplets();
    let [printed, remaining] = tuplets.as_slice() else {
        panic!("expected two factors")
    };
    assert_eq!(printed.tuplet_type(), Some(TupletType::StartStop));
    assert_eq!(
        printed.tuplet_actual(),
        (3, Some((DurationType::Eighth, 1)))
    );
    assert_eq!(
        printed.tuplet_normal(),
        (2, Some((DurationType::Eighth, 1)))
    );
    assert_eq!(printed.actual_show(), Some(TupletShow::Both));
    assert_eq!(printed.normal_show(), Some(TupletShow::Both));
    assert_eq!(printed.bracket(), TupletBracket::Slur);
    assert_eq!(
        (remaining.tuplet_actual().0, remaining.tuplet_normal().0),
        (5, 4)
    );
    assert_eq!(duration.quarter_length(), 4.0 / 15.0);
}

#[test]
fn unmarked_tuplets_keep_the_time_modification_with_no_printed_boundary() {
    let measure = parse_measure(r#"<measure><attributes><divisions>3</divisions></attributes>
        <note><rest/><duration>1</duration><type>eighth</type>
        <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification></note>
    </measure>"#).unwrap();
    let duration = measure.items[0].element.duration().unwrap();
    assert_eq!(duration.quarter_length(), 1.0 / 3.0);
    let tuplets = duration.tuplets();
    assert_eq!(tuplets.len(), 1);
    assert_eq!(tuplets[0].tuplet_type(), None);
}

#[test]
fn chord_members_share_marks_but_keep_each_fingering_in_pitch_order() {
    let measure = parse_measure(r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration>
        <notations><articulations><staccato/></articulations><technical><fingering>5</fingering></technical>
        <arpeggiate/><fermata type="upright">angled</fermata></notations></note>
        <note><chord/><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><articulations><staccato/></articulations><technical><fingering>1</fingering></technical>
        <arpeggiate/><fermata type="upright">angled</fermata></notations></note>
    </measure>"#).unwrap();
    let StreamElement::Chord(chord) = &measure.items[0].element else {
        panic!("expected chord")
    };
    assert_eq!(chord.articulations().len(), 3);
    let fingers: Vec<_> = chord
        .articulations()
        .iter()
        .filter_map(Articulation::finger)
        .collect();
    assert_eq!(fingers, [&Finger::Number(1), &Finger::Number(5)]);
    assert!(matches!(
        chord.expressions(),
        [
            Expression::Fermata(_),
            Expression::Arpeggio(ArpeggioType::Normal)
        ]
    ));
}

#[test]
fn unpitched_notes_keep_display_pitch_stem_notehead_color_and_lyrics() {
    let measure = parse_measure(r##"<measure><attributes><divisions>2</divisions></attributes>
        <note dynamics="80"><unpitched><display-step>F</display-step><display-octave>5</display-octave></unpitched>
        <duration>1</duration><voice>2</voice><type>eighth</type><stem>down</stem>
        <notehead filled="no" parentheses="yes" color="#884422">diamond</notehead>
        <lyric number="2" name="drum" justify="center" placement="below" color="#008800">
        <syllabic>single</syllabic><text>tap</text></lyric></note>
    </measure>"##).unwrap();
    let StreamElement::Unpitched(stroke) = &measure.voices[0].items[0].element else {
        panic!("expected percussion")
    };
    let written = stroke.written();
    assert_eq!(written.pitch().name_with_octave(), "F5");
    assert_eq!(written.stem_direction(), StemDirection::Down);
    assert_eq!(written.color(), Some("#884422"));
    assert_eq!(written.lyrics()[0].text(), "tap");
    assert_eq!(written.lyrics()[0].identifier(), "drum");
}

#[test]
fn miscellaneous_metadata_resolves_standard_names_and_preserves_custom_fields() {
    let mut importer = Importer::default();
    let xml = Xml::parse(
        r#"<score-partwise><identification><miscellaneous>
        <miscellaneous-field name="dcterms:alternative">Second title</miscellaneous-field>
        <miscellaneous-field name="source-edition">First printing</miscellaneous-field>
        <miscellaneous-field>Anonymous</miscellaneous-field>
    </miscellaneous></identification></score-partwise>"#,
    )
    .unwrap();
    let metadata = importer.metadata(&xml);
    assert_eq!(metadata.get("alternativeTitle")[0].text(), "Second title");
    assert_eq!(metadata.get("source-edition")[0].text(), "First printing");
    assert!(metadata.get("").is_empty());
}

#[test]
fn only_the_dotted_normal_value_scales_the_tuplet() {
    let measure = parse_measure(r#"<measure><attributes><divisions>10</divisions></attributes>
        <note><rest/><duration>3</duration><type>eighth</type>
        <time-modification><actual-notes>5</actual-notes><normal-notes>3</normal-notes></time-modification>
        <notations><tuplet type="start" show-number="none" show-type="actual">
          <tuplet-actual><tuplet-number>5</tuplet-number><tuplet-type>eighth</tuplet-type></tuplet-actual>
          <tuplet-normal><tuplet-number>2</tuplet-number><tuplet-type>eighth</tuplet-type><tuplet-dot/></tuplet-normal>
        </tuplet><tuplet type="stop"/></notations></note>
    </measure>"#).unwrap();
    let duration = measure.items[0].element.duration().unwrap();
    let tuplets = duration.tuplets();
    let [printed] = tuplets.as_slice() else {
        panic!("five eighths in the time of two dotted eighths already account for 5:3");
    };
    assert_eq!(
        printed.tuplet_actual(),
        (5, Some((DurationType::Eighth, 0)))
    );
    assert_eq!(
        printed.tuplet_normal(),
        (2, Some((DurationType::Eighth, 1)))
    );
    assert_eq!(printed.actual_show(), Some(TupletShow::Type));
    assert_eq!(printed.bracket(), TupletBracket::None);
    assert_eq!(duration.quarter_length(), 0.3);
}

#[test]
fn technical_marks_preserve_string_fret_and_harmonic_pitch_roles() {
    let technical = Xml::parse(
        r#"<technical>
        <string placement="below">4</string><fret>7</fret>
        <harmonic><artificial/><touching-pitch/></harmonic>
        <harmonic><natural/><sounding-pitch/></harmonic>
    </technical>"#,
    )
    .unwrap();
    let marks: Vec<_> = technical
        .children
        .iter()
        .filter_map(|mark| technical_of(mark, 1.0))
        .collect();
    let [string, fret, artificial, natural] = marks.as_slice() else {
        panic!("expected four technical marks");
    };
    assert_eq!(
        (string.kind(), string.number()),
        (ArticulationKind::StringIndication, 4)
    );
    assert_eq!(string.placement(), Some("below"));
    assert_eq!(
        (fret.kind(), fret.number()),
        (ArticulationKind::FretIndication, 7)
    );
    assert_eq!(
        artificial.harmonic_types(),
        (Some("artificial"), Some("touching"))
    );
    assert_eq!(
        natural.harmonic_types(),
        (Some("natural"), Some("sounding"))
    );
}

#[test]
fn organ_pedal_substitution_is_local_to_each_mark() {
    let measure = parse_measure(r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>3</octave></pitch><duration>1</duration>
        <notations><technical><heel substitution="yes"/><toe substitution="no"/></technical></notations>
        </note></measure>"#).unwrap();
    let StreamElement::Note(note) = &measure.items[0].element else {
        panic!("expected note")
    };
    let [heel, toe] = note.articulations() else {
        panic!("expected heel and toe")
    };
    assert_eq!(heel.kind(), ArticulationKind::OrganHeel);
    assert!(heel.substitution());
    assert_eq!(toe.kind(), ArticulationKind::OrganToe);
    assert!(!toe.substitution());
}

#[test]
fn articulation_and_technical_tags_keep_their_distinct_kinds_and_skip_unknowns() {
    use ArticulationKind::*;
    let notations = Xml::parse("<notations>
        <articulations><staccatissimo/><spiccato/><tenuto/><detached-legato/>
        <scoop/><plop/><doit/><falloff/><breath-mark>comma</breath-mark>
        <caesura/><stress/><unstress/><unknown/><other-articulation>soft</other-articulation></articulations>
        <technical><tap/><fingernails/><handbell>martellato</handbell><unknown/>
        <other-technical>brush</other-technical></technical>
    </notations>").unwrap();
    let articulations = &notations.find("articulations").unwrap().children;
    assert_eq!(
        articulations
            .iter()
            .filter_map(articulation_of)
            .map(|a| a.kind())
            .collect::<Vec<_>>(),
        [
            Staccatissimo,
            Spiccato,
            Tenuto,
            DetachedLegato,
            Scoop,
            Plop,
            Doit,
            Falloff,
            BreathMark,
            Caesura,
            Stress,
            Unstress,
            Articulation,
        ]
    );
    let technical = &notations.find("technical").unwrap().children;
    assert_eq!(
        technical
            .iter()
            .filter_map(|mark| technical_of(mark, 1.0))
            .map(|a| a.kind())
            .collect::<Vec<_>>(),
        [
            FretTap,
            HarpFingerNails,
            HandbellIndication,
            TechnicalIndication
        ]
    );
}

#[test]
fn a_single_tremolo_stays_on_the_note_without_starting_a_span() {
    let (measure, spans) = parse_measure_with_spanners(r##"<measure><attributes><divisions>1</divisions></attributes>
        <note color="#112233"><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration>
        <tie type="start"/><notations><tied type="start"/><non-arpeggiate type="top"/>
        <ornaments><accidental-mark>sharp</accidental-mark><tremolo type="single">2</tremolo></ornaments>
        </notations></note></measure>"##).unwrap();
    assert!(spans.is_empty());
    let StreamElement::Note(note) = &measure.items[0].element else {
        panic!("expected note")
    };
    assert_eq!(note.color(), Some("#112233"));
    assert_eq!(note.tie().unwrap().tie_type(), TieType::Start);
    let [
        Expression::Arpeggio(ArpeggioType::NonArpeggio),
        Expression::Ornament(tremolo),
    ] = note.expressions()
    else {
        panic!("expected non-arpeggiation and a single tremolo")
    };
    assert_eq!(tremolo.kind(), OrnamentKind::Tremolo);
    assert_eq!(tremolo.number_of_marks(), 2);
}

#[test]
fn new_system_margins_and_standalone_staff_details_remain_separate() {
    let measure = parse_measure(r#"<measure><print new-system="yes">
        <system-layout><system-margins><left-margin>12.5</left-margin><right-margin>6</right-margin></system-margins>
        <system-distance>120</system-distance></system-layout></print>
        <attributes><clef number="2" color="black"><sign>percussion</sign></clef>
        <staff-details number="2"><staff-lines>1</staff-lines></staff-details></attributes>
    </measure>"#).unwrap();
    let [system, clef, staff] = measure.items.as_slice() else {
        panic!("expected system, clef and staff")
    };
    let StreamElement::Layout(Layout::System(layout)) = &system.element else {
        panic!("expected system layout")
    };
    assert_eq!(layout.is_new, Some(true));
    assert_eq!(layout.left_margin.unwrap().value(), 12.5);
    assert_eq!(layout.right_margin.unwrap().value(), 6.0);
    assert_eq!(layout.distance.unwrap().value(), 120.0);
    assert_eq!((clef.staff, staff.staff), (2, 2));
    assert!(
        matches!(&clef.element, StreamElement::Clef(c) if c.kind() == crate::clef::ClefKind::PercussionClef)
    );
    assert!(
        matches!(&staff.element, StreamElement::Layout(Layout::Staff(s)) if s.staff_lines == Some(1))
    );
}

#[test]
fn rehearsal_and_navigation_directions_keep_their_staff_and_offset() {
    let measure = parse_measure(r#"<measure><attributes><divisions>2</divisions></attributes>
        <direction placement="above"><direction-type><rehearsal enclosure="Square"> B </rehearsal></direction-type>
        <direction-type><segno/></direction-type><offset>1</offset><staff>2</staff></direction>
        <direction><direction-type><coda/></direction-type><offset>3</offset></direction>
    </measure>"#).unwrap();
    let [mark, segno, coda] = measure.items.as_slice() else {
        panic!("expected three directions")
    };
    assert_eq!((mark.offset, segno.offset, coda.offset), (0.5, 0.5, 1.5));
    assert_eq!((mark.staff, segno.staff), (2, 2));
    let StreamElement::RehearsalMark(mark) = &mark.element else {
        panic!("expected rehearsal mark")
    };
    assert_eq!(mark, &RehearsalMark::new("B"));
    assert_eq!(mark.enclosure(), Some("square"));
    assert_eq!(mark.placement(), Some(Placement::Above));
    assert!(
        matches!(&segno.element, StreamElement::RepeatExpression(m) if m.kind()==RepeatExpressionKind::Segno)
    );
    assert!(
        matches!(&coda.element, StreamElement::RepeatExpression(m) if m.kind()==RepeatExpressionKind::Coda)
    );
}

#[test]
fn free_meter_advances_by_the_music_before_a_return_to_cut_time() {
    let score = read_part(
        r#"<measure number="1"><attributes><divisions>2</divisions>
        <time><senza-misura>libero</senza-misura></time></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>3</duration></note></measure>
        <measure number="2"><attributes><key><fifths>-2</fifths></key>
        <time symbol="cut" color="black"><beats>2</beats><beat-type>2</beat-type></time></attributes>
        <note><rest/><duration>8</duration></note></measure>"#,
    );
    let meters: Vec<_> = score
        .leaves()
        .into_iter()
        .filter_map(|(at, el)| match el {
            StreamElement::TimeSignature(m) => Some((at, m.symbol())),
            _ => None,
        })
        .collect();
    assert_eq!(meters, [(0.0, Some("senza:libero")), (1.5, Some("cut"))]);
    assert!(
        score.leaves().iter().any(|(at, el)| *at == 1.5
            && matches!(el, StreamElement::KeySignature(k) if k.sharps() == -2))
    );
}

#[test]
fn irregular_x_numbers_extend_the_previous_measure_number() {
    let xml = Xml::parse(r#"<measure number="X3" implicit="yes"/>"#).unwrap();
    let mut importer = Importer::default();
    let part_xml = Xml::default();
    let mut part = PartParser::new(&mut importer, &part_xml, &part_xml, "P1");
    part.last_measure_number = 12;
    part.last_number_suffix = Some("a".into());
    let mut parser = MeasureParser::new(&mut part, &xml);
    parser.measure_attributes();
    assert!(parser.measure.hidden);
    assert_eq!(parser.measure.number, 12);
    assert_eq!(parser.measure.suffix.as_deref(), Some("aX3"));
}

#[test]
fn very_fine_offsets_round_to_the_nearest_representable_fraction() {
    assert_eq!(op_frac(1.0 / 65536.0), 1.0 / 65535.0);
    assert_eq!(op_frac(-1.0 / 65536.0), -1.0 / 65535.0);
    assert_eq!(op_frac(1.0 / 150000.0), 0.0);
}

#[test]
fn displayed_rests_use_the_middle_line_of_their_own_staff() {
    let measure = parse_measure(r#"<measure><attributes><divisions>1</divisions><staves>2</staves>
        <clef number="1"><sign>G</sign><line>2</line></clef>
        <clef number="2"><sign>F</sign><line>4</line></clef></attributes>
        <note><rest><display-step>C</display-step><display-octave>4</display-octave></rest>
        <duration>1</duration><notations><fermata/></notations></note>
        <backup><duration>1</duration></backup>
        <note><rest><display-step>C</display-step><display-octave>4</display-octave></rest>
        <duration>1</duration><staff>2</staff><notations><fermata type="inverted">angled</fermata></notations></note>
    </measure>"#).unwrap();
    let rests: Vec<_> = measure
        .items
        .iter()
        .filter_map(|item| match &item.element {
            StreamElement::Rest(rest) => Some(rest),
            _ => None,
        })
        .collect();
    let [treble, bass] = rests.as_slice() else {
        panic!("expected two rests")
    };
    // Middle C is six diatonic steps below B4 and six above D3.
    assert_eq!((treble.step_shift(), bass.step_shift()), (-6, 6));
    assert_eq!(treble.expressions(), [Expression::Fermata(Fermata::new())]);
    let mut angled = Fermata::new();
    angled.set_shape(Some("angled".into()));
    assert_eq!(bass.expressions(), [Expression::Fermata(angled)]);
}

#[test]
fn missing_voice_after_a_chord_inherits_the_chords_voice() {
    let measure = parse_measure(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><rest/><duration>2</duration><voice>1</voice></note>
        <backup><duration>2</duration></backup>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice>
        <notations><slur type="start"/></notations></note>
        <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration>
        <notations><slur type="stop"/></notations></note>
    </measure>"#,
    )
    .unwrap();
    let second = measure.voices.iter().find(|v| v.id == "2").unwrap();
    let [chord, note] = second.items.as_slice() else {
        panic!("expected chord then note")
    };
    assert!(matches!(chord.element, StreamElement::Chord(_)));
    assert!(matches!(note.element, StreamElement::Note(_)));
    assert_eq!((chord.offset, note.offset), (0.0, 1.0));
}

#[test]
fn a_full_measure_rest_in_another_voice_follows_the_meter() {
    let score = read_part(
        r#"<measure number="1"><attributes><divisions>1</divisions>
        <time><beats>3</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>3</duration><voice>1</voice></note>
        <backup><duration>3</duration></backup>
        <note><rest measure="yes"/><duration>4</duration><voice>2</voice><type>whole</type></note>
    </measure>"#,
    );
    let lengths: Vec<_> = score
        .leaves()
        .iter()
        .filter_map(|(_, el)| el.duration().map(Duration::quarter_length))
        .collect();
    assert_eq!(lengths, [3.0, 3.0]);
}

#[test]
fn encoding_prefers_explicit_break_values_over_the_support_type() {
    let xml = Xml::parse(
        r#"<encoding>
        <supports element="print" attribute="new-system" type="yes"/>
        <supports element="print" attribute="new-page" type="yes" value="no"/>
    </encoding>"#,
    )
    .unwrap();
    let encoding = encoding_of(&xml);
    assert!(encoding.system_breaks);
    assert!(!encoding.page_breaks);
}

#[test]
fn symbol_only_pedal_is_distinct_from_a_pedal_line() {
    let (_, spans) = parse_measure_with_spanners(r#"<measure><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><pedal type="start" sign="yes" abbreviated="yes"/></direction-type></direction>
        <note><rest/><duration>1</duration></note>
        <direction><direction-type><pedal type="stop"/></direction-type></direction>
    </measure>"#).unwrap();
    let pedal = spans[0].finish(&Some).pedal().unwrap();
    assert_eq!(pedal.pedal_type, Some(PedalType::Sustain));
    assert_eq!(pedal.form, Some(PedalForm::Symbol));
    assert!(pedal.abbreviated);
}

#[test]
fn bracketed_naturals_can_also_be_parenthesized() {
    for (parentheses, style) in [("no", "bracket"), ("yes", "both")] {
        let xml = Xml::parse(&format!(r#"<accidental bracket="yes" parentheses="{parentheses}" color="blue">natural</accidental>"#)).unwrap();
        let accidental = accidental_of(&xml).unwrap();
        assert_eq!(accidental.display_style(), style);
        assert_eq!(accidental.alter(), 0.0);
    }
}

#[test]
fn tuplet_numbers_alone_keep_the_ratio_without_implying_a_written_value() {
    let measure = parse_measure(r#"<measure><attributes><divisions>3</divisions></attributes>
        <note><rest/><duration>1</duration><type>eighth</type>
        <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>
        <notations><tuplet type="start" bracket="no">
        <tuplet-actual><tuplet-number>3</tuplet-number></tuplet-actual>
        <tuplet-normal><tuplet-number>2</tuplet-number></tuplet-normal>
        </tuplet></notations></note></measure>"#).unwrap();
    let tuplets = measure.items[0].element.duration().unwrap().tuplets();
    let [only] = tuplets.as_slice() else {
        panic!("expected one triplet")
    };
    assert_eq!(only.tuplet_actual(), (3, None));
    assert_eq!(only.tuplet_normal(), (2, None));
    assert_eq!(only.bracket(), TupletBracket::None);
}

#[test]
fn ascending_transposition_counts_the_starting_pitch() {
    let transpose =
        Xml::parse("<transpose><diatonic>2</diatonic><chromatic>3</chromatic></transpose>")
            .unwrap();
    let interval = transpose_interval(&transpose).unwrap();
    assert_eq!(interval.directed_name(), "m3");
    assert_eq!(interval.semitones(), 3.0);
}

#[test]
fn a_part_group_shares_barlines_by_default() {
    let score = from_musicxml_for_lilypond(
        r#"<score-partwise><part-list>
        <part-group type="start" number="1"><group-symbol>bracket</group-symbol></part-group>
        <score-part id="P1"><part-name>Violin</part-name></score-part>
        <score-part id="P2"><part-name>Viola</part-name></score-part>
        <part-group type="stop" number="1"/></part-list>
        <part id="P1"><measure number="1"/></part><part id="P2"><measure number="1"/></part>
    </score-partwise>"#,
    )
    .unwrap();
    let [group] = score.staff_groups() else {
        panic!("expected one group")
    };
    assert_eq!(group.parts(), [0, 1]);
    assert_eq!(group.bar_together(), Some(BarTogether::Yes));
}

#[test]
fn unsupported_measure_and_direction_marks_do_not_move_the_cursor() {
    let measure = parse_measure(r#"<measure><attributes><divisions>1</divisions><instruments>1</instruments>
        <measure-style><slash type="start"/></measure-style></attributes>
        <note><rest/><duration>1</duration></note><bookmark id="entry"/>
        <direction><direction-type><other-direction>listen</other-direction></direction-type></direction>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration></note>
    </measure>"#).unwrap();
    let [rest, note] = measure.items.as_slice() else {
        panic!("expected a rest and a note")
    };
    assert_eq!(
        (rest.offset, note.offset, measure.highest_time()),
        (0.0, 1.0, 2.0)
    );
}

#[test]
fn page_dimensions_do_not_imply_margins_or_fonts() {
    let defaults = Xml::parse(
        "<defaults><page-layout><page-height>1600</page-height></page-layout></defaults>",
    )
    .unwrap();
    let page = score_layout(&defaults).page_layout.unwrap();
    assert_eq!(page.page_height.unwrap().value(), 1600.0);
    assert!(page.left_margin.is_none() && page.right_margin.is_none());
    let style = stream_style(&defaults).unwrap();
    assert!(style.word_font.is_none() && style.music_font.is_none());
}

#[test]
fn text_without_explicit_alignment_or_enclosure_keeps_the_defaults() {
    let credit = Xml::parse("<credit><credit-words>Etude</credit-words></credit>").unwrap();
    let title = text_box(&credit).unwrap();
    assert_eq!(title.style.absolute_y, Some(StyleValue::Whole(500)));
    assert_eq!(title.style.align_horizontal(), None);

    let measure = parse_measure(
        "<measure><direction><direction-type>
        <rehearsal>A</rehearsal></direction-type></direction></measure>",
    )
    .unwrap();
    let StreamElement::RehearsalMark(mark) = &measure.items[0].element else {
        panic!("expected rehearsal mark")
    };
    assert_eq!(mark.enclosure(), None);
    assert_eq!(mark.placement(), None);
}

#[test]
fn composite_lyrics_keep_both_texts_without_syllabic_tags() {
    let xml = Xml::parse("<lyric><text>la</text><elision/><text>voce</text></lyric>").unwrap();
    let lyric = lyric_of(&xml).unwrap();
    let parts = lyric
        .components()
        .iter()
        .map(Lyric::text)
        .collect::<Vec<_>>();
    assert_eq!(parts, ["la", "voce"]);
}

#[test]
fn an_unknown_mode_retains_the_written_fifths_without_creating_a_key_command() {
    let xml = Xml::parse("<key><fifths>-3</fifths><mode>other</mode></key>").unwrap();
    let StreamElement::KeySignature(signature) = key_signature(&xml).unwrap() else {
        panic!("expected the original signature")
    };
    assert_eq!(signature.sharps(), -3);
}

#[test]
fn import_errors_identify_the_part_and_the_original_measure_number() {
    for (element, message) in [
        (
            r#"<barline><repeat/></barline>"#,
            "Repeat sign direction is required",
        ),
        (
            r#"<direction><direction-type><rehearsal enclosure="cloud">A</rehearsal></direction-type></direction>"#,
            "Not a supported enclosure: 'cloud'",
        ),
        (
            "<attributes><measure-style><multiple-rest>2.5</multiple-rest></measure-style></attributes>",
            "invalid literal for int() with base 10: '2.5'",
        ),
        (
            "<harmony><bass/><kind>major</kind></harmony>",
            "bass-step missing",
        ),
        (
            "<harmony><function>V</function><kind>major</kind></harmony>",
            "reading a chord symbol given by function is not supported yet",
        ),
        (
            "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><beam>sideways</beam></note>",
            "unexpected beam type encountered (sideways)",
        ),
        (
            r#"<note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><notations><slide type="start" line-type="curl"/></notations></note>"#,
            "not a valid value: curl",
        ),
    ] {
        let xml = format!(
            r#"<score-partwise><part-list>
            <score-part id="P2"><part-name>Violin</part-name></score-part></part-list>
            <part id="P2"><measure number="12a">{element}</measure></part></score-partwise>"#
        );
        let Error::MusicXml(error) = from_musicxml_for_lilypond(&xml).unwrap_err() else {
            panic!("missing import diagnostic for {element}");
        };
        assert_eq!(error.message, message);
        assert_eq!(error.position.unwrap().to_string(), "part P2, measure 12a");
    }
}

#[test]
fn a_frame_rejects_invalid_markings_on_an_otherwise_valid_fret() {
    for (mark, message) in [
        ("<fingering>10</fingering>", "unsupported frame fingering"),
        (r#"<barre type="continue"/>"#, "unsupported frame barre"),
    ] {
        let xml = format!(
            "<measure><harmony><root><root-step>C</root-step></root><kind>major</kind>
            <frame><frame-strings>6</frame-strings><frame-note><string>1</string><fret>3</fret>
            {mark}</frame-note></frame></harmony></measure>"
        );
        let Err(Error::MusicXml(error)) = parse_measure(&xml) else {
            panic!("expected a frame error for {mark}");
        };
        assert_eq!(error.message, message);
    }
}

#[test]
fn resuming_a_symbol_at_its_start_adds_a_line_but_a_later_gap_has_two_events() {
    let (measure, spans) = parse_measure_with_spanners(
        r#"<measure>
        <attributes><divisions>1</divisions></attributes>
        <direction><direction-type><pedal type="start" sign="yes"/></direction-type></direction>
        <direction><direction-type><pedal type="resume"/></direction-type></direction>
        <note><rest/><duration>1</duration></note>
        <direction><direction-type><pedal type="discontinue"/></direction-type></direction>
        <note><rest/><duration>2</duration></note>
        <direction><direction-type><pedal type="resume"/></direction-type></direction>
        <note><rest/><duration>1</duration></note>
        <direction><direction-type><pedal type="stop"/></direction-type></direction>
    </measure>"#,
    )
    .unwrap();
    let [span] = spans.as_slice() else {
        panic!("expected one pedal span")
    };
    assert!(span.complete);
    assert_eq!(span.pedal.form, Some(PedalForm::SymbolLine));
    let gaps: Vec<_> = measure
        .items
        .iter()
        .filter_map(|item| match &item.element {
            StreamElement::PedalObject(event) => Some((item.offset, event.kind())),
            _ => None,
        })
        .collect();
    assert_eq!(
        gaps,
        [
            (1.0, PedalObjectKind::GapStart),
            (3.0, PedalObjectKind::GapEnd)
        ]
    );
}

#[test]
fn sostenuto_does_not_emit_sustain_playback_boundaries() {
    let (measure, spans) = parse_measure_with_spanners(
        r#"<measure>
        <direction><direction-type><pedal type="sostenuto" line="yes"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><pedal type="stop"/></direction-type></direction>
    </measure>"#,
    )
    .unwrap();
    assert_eq!(spans[0].pedal.pedal_type, Some(PedalType::Sostenuto));
    assert!(spans[0].complete);
    assert!(
        !measure
            .items
            .iter()
            .any(|item| matches!(item.element, StreamElement::PedalBoundary(_)))
    );
}

#[test]
fn a_slur_stop_can_precede_its_start_in_another_voice_at_the_same_beat() {
    let score = read_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice>
        <notations><slur type="stop" number="3"/></notations></note>
        <backup><duration>1</duration></backup>
        <note><grace/><pitch><step>G</step><octave>3</octave></pitch><voice>2</voice>
        <notations><slur type="start" number="3"/></notations></note>
        <note><pitch><step>A</step><octave>3</octave></pitch><duration>1</duration><voice>2</voice></note></measure>"#,
    );
    let [slur] = score.spanners() else {
        panic!("expected a cross-voice slur")
    };
    let (start, end) = slur.slur_pitches().unwrap();
    assert_eq!(start.name_with_octave(), "G3");
    assert_eq!(end.name_with_octave(), "D4");
    let leaves = score.leaves();
    let (offset, StreamElement::Note(grace)) = leaves[slur.spanned()[0].unwrap()] else {
        panic!("expected a grace note");
    };
    assert_eq!(offset, 0.0);
    let duration = grace.duration().unwrap();
    assert!(duration.grace().unwrap().slash());
    assert_eq!(duration.quarter_length(), 0.0);
    assert_eq!(duration.components(), [(DurationType::Eighth, 0)]);
}

#[test]
fn only_finale_loses_the_trailing_forward_in_the_last_measure() {
    for (software, expected) in [("Finale 27", 1), ("MuseScore", 2)] {
        let score = from_musicxml_for_lilypond(&format!(r#"<score-partwise>
            <identification><encoding><software>{software}</software></encoding></identification>
            <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
            <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
            <note><rest/><duration>1</duration></note><forward><duration>1</duration></forward></measure>
            <measure number="2"><note><rest/><duration>1</duration></note>
            <forward><duration>1</duration></forward></measure></part></score-partwise>"#)).unwrap();
        assert_eq!(
            score
                .leaves()
                .iter()
                .filter(|(_, element)| matches!(element, StreamElement::Rest(r) if r.hidden()))
                .count(),
            expected,
            "{software}"
        );
    }
}

#[test]
fn hook_directions_and_beam_levels_follow_document_order() {
    for (hook, expected) in [
        ("forward hook", Beam::ForwardHook),
        ("backward hook", Beam::BackwardHook),
    ] {
        let note = Xml::parse(&format!(
            r#"<note><beam number="1">continue</beam>
            <beam number="2">{hook}</beam></note>"#
        ))
        .unwrap();
        let levels = beams_of(&note.find_all("beam").collect::<Vec<_>>()).unwrap();
        assert_eq!(levels.beams(), [Beam::Continue, expected]);
    }
}

#[test]
fn an_explicit_accidental_can_differ_from_the_sounding_alteration() {
    let note = Xml::parse(
        r#"<note><pitch><step>G</step><alter>0.75</alter><octave>4</octave></pitch>
        <accidental parentheses="yes">quarter-sharp</accidental></note>"#,
    )
    .unwrap();
    let pitch = pitch_of(&note).unwrap();
    assert_eq!(pitch.name_with_octave(), "G~4");
    assert_eq!(pitch.ps(), 67.75);
    let written = pitch.written_accidental().unwrap();
    assert_eq!(written.display_status(), Some(true));
    assert_eq!(written.display_style(), "parentheses");

    let implicit = Xml::parse(
        "<note><pitch><step>G</step><alter>0.75</alter><octave>4</octave></pitch></note>",
    )
    .unwrap();
    let Err(Error::MusicXml(error)) = pitch_of(&implicit) else {
        panic!("expected an unsupported alteration without a written accidental");
    };
    assert_eq!(error.message, "incorrect accidental 0.75 for pitch");
}

#[test]
fn key_alterations_are_paired_with_only_their_own_written_accidentals() {
    let key = Xml::parse("<key>
        <key-step>F</key-step><key-alter>1</key-alter>
        <key-step>C</key-step><key-alter>0.75</key-alter><key-accidental>sharp-up</key-accidental>
        <key-step>B</key-step><key-alter>-0.5</key-alter><key-accidental>quarter-flat</key-accidental>
    </key>").unwrap();
    let pitches = non_traditional_key(&key)
        .unwrap()
        .altered_pitches()
        .unwrap();
    let values: Vec<_> = pitches
        .iter()
        .map(|pitch| (pitch.accidental().name(), pitch.alter()))
        .collect();
    assert_eq!(
        values,
        [("sharp", 1.0), ("sharp-up", 0.75), ("half-flat", -0.5)]
    );
}

#[test]
fn out_of_range_diatonic_transposition_is_a_read_error() {
    let xml = Xml::parse(
        "<transpose><diatonic>2147483646</diatonic><chromatic>1</chromatic></transpose>",
    )
    .unwrap();
    assert!(transpose_interval(&xml).is_err());
}

#[test]
fn unsupported_direction_types_do_not_create_spans_or_drop_the_next_note() {
    let (measure, spans) = parse_measure_with_spanners(
        r#"<measure>
        <direction><direction-type><wedge type="invalid"/></direction-type></direction>
        <direction><direction-type><bracket type="invalid"/></direction-type></direction>
        <direction><direction-type><octave-shift type="invalid"/></direction-type></direction>
        <direction><direction-type><pedal type="invalid"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
    </measure>"#,
    )
    .unwrap();
    assert!(spans.is_empty());
    assert_eq!(measure.items.len(), 1);
    assert!(
        matches!(&measure.items[0].element, StreamElement::Note(n) if n.pitch().name_with_octave()=="D4")
    );
}

#[test]
fn omitted_clef_lines_and_nonpitched_signs_follow_musicxml_import_defaults() {
    use crate::clef::ClefKind;
    for (sign, kind) in [
        ("G", ClefKind::TrebleClef),
        ("F", ClefKind::BassClef),
        ("C", ClefKind::TenorClef),
        ("TAB", ClefKind::TabClef),
        ("none", ClefKind::NoClef),
        ("jianpu", ClefKind::JianpuClef),
    ] {
        let xml = Xml::parse(&format!("<clef><sign>{sign}</sign></clef>")).unwrap();
        assert_eq!(clef_of(&xml).unwrap().kind(), kind);
    }
}

#[test]
fn nested_tuplets_reject_unrepresentable_residual_counts() {
    for levels in [4, 2] {
        let tuplets = (1..=levels)
            .map(|number| {
                format!(
                    r#"<tuplet type="start" number="{number}">
            <tuplet-actual><tuplet-number>1</tuplet-number></tuplet-actual>
            <tuplet-normal><tuplet-number>65536</tuplet-number></tuplet-normal>
        </tuplet>"#
                )
            })
            .collect::<String>();
        let xml = format!("<measure><note><rest/><duration>1</duration><type>quarter</type>
            <time-modification><actual-notes>1</actual-notes><normal-notes>1</normal-notes></time-modification>
            <notations>{tuplets}</notations></note></measure>");
        assert!(
            matches!(parse_measure(&xml), Err(Error::MusicXml(error))
                if error.message == "nested tuplet ratio is too large"),
            "{levels} levels"
        );
    }
}

#[test]
fn chord_members_keep_per_pitch_technical_marks_and_share_pizzicato() {
    use ArticulationKind::*;
    let measure = parse_measure(r#"<measure>
        <note pizzicato="yes"><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><technical><string>3</string><fret>2</fret><pluck>p</pluck><tap/><bend><bend-alter>1</bend-alter></bend></technical></notations></note>
        <note pizzicato="yes"><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration>
        <notations><technical><string>2</string><fret>1</fret><pluck>i</pluck><tap/><bend><bend-alter>2</bend-alter></bend></technical></notations></note>
    </measure>"#).unwrap();
    let StreamElement::Chord(chord) = &measure.items[0].element else {
        panic!("expected chord")
    };
    let marks = chord
        .articulations()
        .iter()
        .map(|mark| mark.kind())
        .collect::<Vec<_>>();
    assert_eq!(
        marks,
        [
            Pizzicato,
            StringIndication,
            FretIndication,
            FrettedPluck,
            FretTap,
            FretBend,
            StringIndication,
            FretIndication,
            FrettedPluck,
            FretTap,
            FretBend
        ]
    );
}

#[test]
fn shake_and_mordents_accept_accidental_marks_but_schleifer_does_not() {
    for (tag, expected) in [
        ("shake", Some(-1.0)),
        ("mordent", Some(-1.0)),
        ("inverted-mordent", Some(-1.0)),
        ("schleifer", None),
        ("other-ornament", None),
    ] {
        let measure = parse_measure(&format!("<measure><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
            <notations><ornaments><{tag}/><accidental-mark>flat</accidental-mark></ornaments></notations>
        </note></measure>")).unwrap();
        let StreamElement::Note(note) = &measure.items[0].element else {
            panic!("expected note")
        };
        let [Expression::Ornament(ornament)] = note.expressions() else {
            panic!("missing {tag}")
        };
        assert_eq!(
            ornament.accidental().map(Accidental::alter),
            expected,
            "{tag}"
        );
        assert_eq!(ornament.placement(), expected.map(|_| "above"));
    }
}

#[test]
fn large_nested_tuplet_factors_cancel_before_the_remaining_count_is_checked() {
    let mut marks = String::new();
    for number in 0..7 {
        let (actual, normal) = if number < 3 { (1, 65535) } else { (65535, 1) };
        marks.push_str(&format!(
            r#"<tuplet type="start" number="{number}">
            <tuplet-actual><tuplet-number>{actual}</tuplet-number></tuplet-actual>
            <tuplet-normal><tuplet-number>{normal}</tuplet-number></tuplet-normal>
        </tuplet>"#
        ));
    }
    let measure = parse_measure(&format!("<measure><attributes><divisions>65535</divisions></attributes>
        <note><rest/><duration>1</duration><type>quarter</type>
        <time-modification><actual-notes>65535</actual-notes><normal-notes>1</normal-notes></time-modification>
        <notations>{marks}</notations></note></measure>")).unwrap();
    let duration = measure.items[0].element.duration().unwrap();
    assert_eq!(duration.tuplets().len(), 7);
    assert_eq!(duration.quarter_length(), 1.0 / 65535.0);
}

#[test]
fn a_tuplet_ratio_that_rounds_to_zero_reports_its_measure() {
    let xml = r#"<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="9"><note><rest/><duration>1</duration><type>quarter</type>
        <time-modification><actual-notes>1048576</actual-notes><normal-notes>1</normal-notes></time-modification>
        </note></measure></part></score-partwise>"#;
    let Err(Error::MusicXml(error)) = from_musicxml_for_lilypond(xml) else {
        panic!("expected a positioned tuplet error");
    };
    assert_eq!(error.message, "invalid tuplet ratio");
    assert_eq!(error.position.unwrap().to_string(), "part P1, measure 9");
}

#[test]
fn a_turn_with_no_accidental_placement_alters_only_the_upper_neighbor() {
    let measure = parse_measure(r#"<measure><note>
        <pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><ornaments><turn/><accidental-mark>sharp</accidental-mark></ornaments></notations>
    </note></measure>"#).unwrap();
    let StreamElement::Note(note) = &measure.items[0].element else {
        panic!("expected a note");
    };
    let [Expression::Ornament(turn)] = note.expressions() else {
        panic!("expected a turn");
    };
    assert_eq!(turn.kind(), OrnamentKind::Turn);
    assert_eq!(turn.upper_accidental().unwrap().alter(), 1.0);
    assert!(turn.lower_accidental().is_none());
    assert!(turn.accidental().is_none());
}

#[test]
fn a_mixed_percussion_chord_keeps_member_order_and_merges_marks_lowest_first() {
    let measure = parse_measure(r#"<measure><attributes><divisions>2</divisions></attributes>
        <note><unpitched><display-step>F</display-step><display-octave>5</display-octave></unpitched>
            <duration>1</duration><type>eighth</type><beam number="1">begin</beam>
            <notations><ornaments><trill-mark placement="above"/><turn/></ornaments></notations>
        </note>
        <note><chord/><pitch><step>C</step><octave>4</octave></pitch>
            <duration>1</duration><type>eighth</type>
            <notations><ornaments><trill-mark placement="below"/></ornaments></notations>
        </note></measure>"#).unwrap();
    let StreamElement::PercussionChord(chord) = &measure.items[0].element else {
        panic!("expected a percussion chord");
    };
    let written = chord.written();
    assert_eq!(written.duration().unwrap().quarter_length(), 0.5);
    assert_eq!(written.beams().beams().len(), 1);
    let [stroke, pitched] = written.notes() else {
        panic!("expected two members");
    };
    assert_eq!(stroke.pitch().name_with_octave(), "F5");
    assert_eq!(pitched.pitch().name_with_octave(), "C4");
    assert!(stroke.beams().is_empty());
    assert!(stroke.expressions().is_empty() && pitched.expressions().is_empty());
    let [Expression::Ornament(trill), Expression::Ornament(turn)] = written.expressions() else {
        panic!("expected one trill and one turn");
    };
    assert_eq!(trill.kind(), OrnamentKind::Trill);
    assert_eq!(trill.placement(), Some("below"));
    assert_eq!(turn.kind(), OrnamentKind::Turn);
}

#[test]
fn a_single_note_tuplet_keeps_its_explicit_boundary_and_ignores_unknown_types() {
    for (kind, expected) in [
        ("startStop", Some(TupletType::StartStop)),
        ("unknown", None),
    ] {
        let measure = parse_measure(&format!(r#"<measure><attributes><divisions>3</divisions></attributes>
            <note><rest/><duration>1</duration><type>eighth</type>
            <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>
            <notations><tuplet type="{kind}"/></notations></note></measure>"#)).unwrap();
        let tuplets = measure.items[0].element.duration().unwrap().tuplets();
        assert_eq!(tuplets.len(), 1);
        assert_eq!(tuplets[0].tuplet_type(), expected);
    }
}

#[test]
fn oversized_midi_numbers_do_not_wrap_to_valid_programs_channels_or_drums() {
    for (fields, kind, warning_count) in [
        (
            "<midi-program>257</midi-program><midi-channel>257</midi-channel>",
            "Instrument",
            0,
        ),
        (
            "<midi-unpitched>296</midi-unpitched>",
            "UnpitchedPercussion",
            1,
        ),
    ] {
        let part = Xml::parse(&format!(
            "<score-part><midi-instrument>{fields}</midi-instrument></score-part>"
        ))
        .unwrap();
        let mut warnings = Vec::new();
        let instrument = default_instrument(&part, &mut warnings);
        assert_eq!(instrument.kind(), kind, "{fields}");
        assert_ne!(instrument.midi_channel(), Some(0));
        assert_eq!(warnings.len(), warning_count);
    }
}

#[test]
fn metronome_uses_the_first_numeric_count_and_defaults_to_quarters() {
    let xml = Xml::parse(
        "<metronome><per-minute>slow</per-minute>
        <per-minute>87.25</per-minute><per-minute>100</per-minute></metronome>",
    )
    .unwrap();
    let StreamElement::MetronomeMark(mark) = metronome(&xml, Some(Placement::Above)).unwrap()
    else {
        panic!("expected a tempo mark");
    };
    assert_eq!(mark.number(), Some(87.25));
    assert_eq!(mark.referent().quarter_length(), 1.0);
    assert_eq!(mark.placement(), Some(Placement::Above));
}

#[test]
fn tied_line_style_survives_an_unknown_placement() {
    let xml = Xml::parse(
        r#"<note><tie type="start"/>
        <notations><tied line-type="hidden" placement="sideways"/></notations></note>"#,
    )
    .unwrap();
    let tie = tie_of(&xml).unwrap();
    assert_eq!(tie.style(), TieStyle::Hidden);
    assert_eq!(tie.placement(), None);
}

#[test]
fn same_beat_directions_and_harmony_sort_before_the_slurred_attack() {
    let score = read_part(
        r#"<measure number="1">
        <attributes><divisions>1</divisions></attributes>
        <harmony><root><root-step>C</root-step></root><kind>major</kind></harmony>
        <direction><direction-type><metronome><beat-unit>quarter</beat-unit>
            <per-minute>90</per-minute></metronome></direction-type></direction>
        <barline location="middle"><bar-style>light-light</bar-style></barline>
        <direction><direction-type><rehearsal>A</rehearsal></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
            <notations><slur type="start"/></notations></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration>
            <notations><slur type="stop"/></notations></note>
    </measure>"#,
    );
    let part = score.parts()[0];
    let measure = part.measures()[0];
    let leaves = measure.leaves();
    assert!(matches!(
        leaves.as_slice(),
        [
            (0.0, StreamElement::RehearsalMark(_)),
            (0.0, StreamElement::Barline(_)),
            (0.0, StreamElement::MetronomeMark(_)),
            (0.0, StreamElement::ChordSymbol(_)),
            (0.0, StreamElement::Note(_)),
            (1.0, StreamElement::Note(_)),
        ]
    ));
    let score_leaves = score.leaves();
    let slur = score
        .spanners()
        .iter()
        .find(|span| span.kind() == SpannerKind::Slur)
        .unwrap();
    let pitches: Vec<_> = slur
        .spanned()
        .iter()
        .map(|index| {
            let StreamElement::Note(note) = score_leaves[index.unwrap()].1 else {
                panic!("slur endpoint must be a note")
            };
            note.pitch().name_with_octave()
        })
        .collect();
    assert_eq!(pitches, ["C4", "D4"]);
}

#[test]
fn unknown_tie_line_type_keeps_the_default_style() {
    let xml = Xml::parse(
        r#"<note><tie type="stop"/>
        <notations><tied line-type="other"/></notations></note>"#,
    )
    .unwrap();
    let tie = tie_of(&xml).unwrap();
    assert_eq!(tie.tie_type(), TieType::Stop);
    assert_eq!(tie.style(), TieStyle::Normal);
}

#[test]
fn anonymous_forward_after_backup_only_moves_the_cursor() {
    let measure = parse_measure(
        r#"<measure>
            <attributes><divisions>2</divisions></attributes>
            <note><rest/><duration>6</duration><voice>A</voice></note>
            <backup><duration>6</duration></backup>
            <forward><duration>1</duration></forward>
            <forward><duration>2</duration></forward>
            <note><rest/><duration>2</duration><voice>B</voice></note>
            <forward><duration>3</duration></forward>
        </measure>"#,
    )
    .unwrap();
    assert_eq!(measure.voices[0].items.len(), 1);
    assert_eq!(measure.voices[1].items[0].offset, 1.5);
    assert_eq!(measure.highest_time(), 4.0);
}

#[test]
fn overlapping_intervals_share_only_free_voices() {
    let measure = parse_measure(
        r#"<measure>
            <attributes><divisions>1</divisions></attributes>
            <note><rest/><duration>4</duration><voice>1</voice></note>
            <backup><duration>4</duration></backup>
            <note><rest/><duration>2</duration><voice>1</voice></note>
            <backup><duration>1</duration></backup>
            <note><rest/><duration>1</duration><voice>1</voice></note>
            <note><rest/><duration>2</duration><voice>1</voice></note>
            <backup><duration>4</duration></backup>
            <note><rest/><duration>4</duration><voice>2</voice></note>
        </measure>"#,
    )
    .unwrap();
    let (stream, _) = build_measure(measure);
    let voices = measure_voices(&stream);
    assert_eq!(voices.len(), 4);
    assert_eq!(voices[0].id(), Some("1"));
    assert_eq!(voices[1].id(), Some("2"));
    let ids: std::collections::HashSet<_> = voices.iter().map(|voice| voice.id()).collect();
    assert_eq!(ids.len(), 4);
    for voice in voices {
        assert!(
            voice
                .events()
                .windows(2)
                .all(|pair| pair[0].offset() + pair[0].element().quarter_length()
                    <= pair[1].offset())
        );
    }
}

#[test]
fn a_continuing_line_stays_together_when_the_original_voice_becomes_free() {
    let measure = parse_measure(
        r#"<measure>
            <attributes><divisions>1</divisions></attributes>
            <note><rest/><duration>2</duration><voice>top</voice></note>
            <backup><duration>2</duration></backup>
            <note><rest/><duration>2</duration><voice>top</voice></note>
            <note><rest/><duration>1</duration><voice>top</voice></note>
            <backup><duration>3</duration></backup>
            <note><rest/><duration>3</duration><voice>top-parallel-1</voice></note>
        </measure>"#,
    )
    .unwrap();
    let (stream, _) = build_measure(measure);
    let voices = measure_voices(&stream);
    assert_eq!(voices.len(), 3);
    assert_eq!(voices[0].events().len(), 1);
    assert_eq!(voices[1].id(), Some("top-parallel-1"));
    assert_ne!(voices[2].id(), voices[1].id());
    assert_eq!(voices[2].events().len(), 2);
    assert_eq!(voices[2].events()[1].offset(), 2.0);
}

fn measure_voices(measure: &Stream) -> Vec<&Stream> {
    measure
        .events()
        .iter()
        .filter_map(|event| match event.element() {
            StreamElement::Stream(voice) if voice.kind() == StreamKind::Voice => {
                Some(voice.as_ref())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn unpitched_strokes_retain_their_own_instrument_in_an_unmapped_part() {
    let (score, _) = read_score(r#"<score-partwise><part-list><score-part id="P">
        <part-name>Percussion</part-name>
        <score-instrument id="S"><instrument-name>Snare</instrument-name></score-instrument>
        <score-instrument id="T"><instrument-name>Triangle</instrument-name>
            <instrument-sound>metal.triangle</instrument-sound></score-instrument>
        <midi-instrument id="T"><midi-channel>3</midi-channel><midi-unpitched>82</midi-unpitched></midi-instrument>
        </score-part></part-list><part id="P"><measure number="1">
        <attributes><divisions>1</divisions></attributes>
        <note><unpitched/><duration>1</duration><instrument id="T"/></note>
        <note><unpitched/><duration>1</duration><instrument id="S"/></note>
        </measure></part></score-partwise>"#).unwrap();
    let strokes: Vec<_> = score
        .recurse()
        .into_iter()
        .filter_map(|(_, element)| {
            if let StreamElement::Unpitched(stroke) = element {
                stroke.stored_instrument()
            } else {
                None
            }
        })
        .collect();
    assert_eq!(strokes.len(), 2);
    assert_eq!(strokes[0].best_name(), Some("Triangle"));
    assert_eq!(strokes[0].midi_channel(), Some(2));
    assert_eq!(strokes[0].percussion_pitch(), Some(81));
    assert_eq!(strokes[0].sound(), Some("metal.triangle"));
    assert_eq!(strokes[1].best_name(), Some("Snare"));
}
