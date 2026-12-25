use super::*;
use crate::duration::DurationType;
use crate::stream::StreamEvent;

#[test]
fn escapes_quotes_and_backslashes_in_lilypond_strings() {
    assert_eq!(string_literal(r#"A "B" \ C♯"#), r#""A \"B\" \\ C♯""#);
}

#[test]
fn spells_accidentals_and_octaves_in_absolute_pitch() {
    for (name, expected) in [
        ("B-1", "bes,,"),
        ("C3", "c"),
        ("D`4", "deh'"),
        ("F#4", "fis'"),
        ("G##5", "gisis''"),
    ] {
        let pitch = Pitch::from_name(name).unwrap();
        assert_eq!(base_name(&pitch) + &octave_marks(&pitch).unwrap(), expected);
    }
    let mut natural = Pitch::from_name("F4").unwrap();
    natural.set_written_accidental(Some(crate::pitch::Accidental::natural()));
    assert_eq!(base_name(&natural), "f");
    assert!(octave_marks(&Pitch::from_name("C").unwrap()).is_err());
}

#[test]
fn duration_numbers_keep_dots_separate_from_the_base_value() {
    for (kind, dots, expected) in [
        (DurationType::Sixteenth, 2, "16"),
        (DurationType::Breve, 1, r"\breve"),
        (DurationType::Longa, 0, r"\longa"),
        (DurationType::Maxima, 0, r"\maxima"),
        (DurationType::DuplexMaxima, 0, r"\maxima*2"),
    ] {
        let written = Duration::from_type_with_dots(kind, dots);
        assert_eq!(
            duration_number(&written).unwrap(),
            (expected.to_owned(), dots)
        );
    }
}

#[test]
fn rejects_zero_and_unsplit_complex_durations_as_single_values() {
    for length in [0.0, 1.25] {
        let error = duration_number(&Duration::new(length).unwrap()).unwrap_err();
        assert!(matches!(error, Error::Notation(message) if message.contains("quarter notes")));
    }
}

#[test]
fn additive_meter_preserves_beat_groups_in_order() {
    let meter = TimeSignature::from_ratio_string("3/8+2/8").unwrap();
    assert_eq!(time_scheme(&meter).trim(), r"\time #'((3 . 8) (2 . 8))");
}

#[test]
fn free_meter_omits_the_signature_and_quotes_the_optional_label() {
    let mut meter = TimeSignature::common();
    meter.set_symbol(Some("senza:".into()));
    assert_eq!(
        time_scheme(&meter).trim(),
        r"\cadenzaOn \omit Staff.TimeSignature"
    );
    meter.set_symbol(Some(r#"senza:libero "A""#.into()));
    assert_eq!(
        time_scheme(&meter).trim(),
        r#"\cadenzaOn \omit Staff.TimeSignature \mark \markup "libero \"A\"""#
    );
}

#[test]
fn grace_slash_selects_the_command_and_preserves_written_dots() {
    for (slash, expected) in [(true, r"\acciaccatura"), (false, r"\grace")] {
        let mut duration =
            Duration::from_type_with_dots(DurationType::Sixteenth, 1).grace_duration();
        let mut marks = crate::duration::Grace::new();
        marks.set_slash(slash);
        duration.set_grace(Some(marks));
        let element = StreamElement::Note(Note::from_name("D4").unwrap().with_duration(duration));
        let mut converter = Converter::new();
        converter.append_element(&element).unwrap();
        let text = converter.tree.str_of(converter.top);
        assert_eq!(
            text.split_whitespace().collect::<Vec<_>>(),
            [expected, "{", "d'", "16.", "}"]
        );
    }
}

#[test]
fn grace_padding_only_counts_other_grace_notes_at_the_same_onset() {
    let mut stream = Stream::with_kind(StreamKind::Voice);
    for (offset, kind) in [
        (0.0, DurationType::Eighth),
        (0.0, DurationType::Sixteenth),
        (0.0, DurationType::ThirtySecond),
        (1.0, DurationType::Eighth),
    ] {
        let duration = Duration::from_type(kind).grace_duration();
        stream.insert(
            offset,
            Note::from_name("C4").unwrap().with_duration(duration),
        );
    }
    stream.insert(
        0.0,
        Note::from_name("D4")
            .unwrap()
            .with_duration(Duration::quarter()),
    );

    let mut padding = HashMap::new();
    collect_grace_padding(&stream, &mut padding).unwrap();
    assert_eq!(padding.len(), 4);
    let middle = padding.values().find(|p| p.index == 1).unwrap();
    assert_eq!(middle.skips(true).trim(), "s8");
    assert_eq!(middle.skips(false).trim(), "s32");
    assert_eq!(middle.total, 0.875);
    assert_eq!(middle.remaining, 0.375);
}

#[test]
fn ignoring_page_layout_suppresses_both_page_and_system_breaks() {
    use crate::layout::Layout;

    let breaks = [
        StreamElement::Layout(Layout::System(Default::default())),
        StreamElement::Layout(Layout::Page(Default::default())),
    ];
    for ignore in [false, true] {
        let mut converter = Converter::new();
        converter.ignore_page_layout = ignore;
        for mark in &breaks {
            converter.append_element(mark).unwrap();
        }
        let text = converter.tree.str_of(converter.top);
        if ignore {
            assert!(text.trim().is_empty());
        } else {
            assert_eq!(
                text.split_whitespace().collect::<Vec<_>>(),
                [r"\break", r"\pageBreak"]
            );
        }
    }
}

#[test]
fn unpaired_repeat_start_prints_a_barline_without_opening_a_volta() {
    let mut measure = Stream::with_kind(StreamKind::Measure);
    measure.set_left_barline(Some(crate::bar::Barline::repeat(
        RepeatDirection::Start,
        None,
    )));
    measure.insert(0.0, Rest::new(Duration::from_type(DurationType::Whole)));
    let text = written(&measure);
    assert!(text.contains(r#"\bar ".|:""#));
    assert!(!text.contains(r"\repeat"));
}

#[test]
fn implicit_repeat_start_and_numbered_endings_form_one_volta_group() {
    use crate::bar::{Barline, Ending};

    let mut part = Stream::with_kind(StreamKind::Part);
    for (index, pitch) in ["C4", "D4", "E4"].into_iter().enumerate() {
        let mut measure = Stream::with_kind(StreamKind::Measure);
        measure.insert(
            0.0,
            Note::from_name(pitch)
                .unwrap()
                .with_duration(Duration::from_type(DurationType::Whole)),
        );
        if index == 1 {
            measure.set_right_barline(Some(Barline::repeat(RepeatDirection::End, Some(3))));
            measure.set_ending(Some(Ending::new(vec![1, 2], true, true)));
        } else if index == 2 {
            measure.set_ending(Some(Ending::new(vec![3], true, true)));
        }
        part.insert(4.0 * index as f64, StreamElement::Stream(Box::new(measure)));
    }

    let text = written(&part);
    assert_eq!(text.matches(r"\repeat").count(), 1);
    assert_eq!(text.matches(r"\alternative").count(), 1);
    assert_in_order(
        &text,
        &[
            r"\repeat volta 3",
            "c' 1",
            r"\alternative",
            r"\volta #'(1 2)",
            "d' 1",
            r"\volta 3",
            "e' 1",
        ],
    );
}

#[test]
fn pitched_and_percussion_clefs_use_their_lilypond_names() {
    for (name, shift, expected) in [
        ("G2", -1, "treble_8"),
        ("F4", 1, "bass^8"),
        ("C3", 0, "alto"),
        ("C4", 0, "tenor"),
        ("percussion", 0, "percussion"),
    ] {
        let clef = Clef::from_string(name, shift).unwrap();
        assert_eq!(clef_scheme(&clef).trim(), format!(r#"\clef "{expected}""#));
    }
}

#[test]
fn tempo_uses_the_written_beat_and_omits_sound_only_marks() {
    let mut dotted = MetronomeMark::default();
    dotted.set_referent(Duration::new(1.5).unwrap());
    dotted.set_number(72.5);
    assert_eq!(
        tempo_scheme(&dotted)
            .unwrap()
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>(),
        [r"\tempo", "4.", "=", "72.5"]
    );
    let sound = MetronomeMark::default().with_number_sounding(90.0);
    assert_eq!(tempo_scheme(&sound).unwrap(), None);
}

#[test]
fn dynamics_distinguish_native_commands_custom_scripts_and_unknown_text() {
    assert_eq!(dynamic_expression(dynamic_command("sfz").unwrap()), r"\sfz");
    assert_eq!(
        dynamic_expression(dynamic_command("sffz").unwrap()),
        r#"#(make-dynamic-script "sffz")"#
    );
    assert_eq!(dynamic_command("molto forte"), None);
    let mut converter = Converter::new();
    converter
        .append_owned(
            crate::dynamics::Dynamic::new("molto forte").into(),
            &Default::default(),
        )
        .unwrap();
    assert!(converter.tree.str_of(converter.top).trim().is_empty());
}

#[test]
fn partial_chord_ties_attach_to_individual_pitches_before_the_duration() {
    let mut chord = Chord::new(
        "C4 E4 G4"
            .split_whitespace()
            .map(|name| Note::from_name(name).unwrap())
            .collect(),
    );
    chord.set_duration(Duration::from_type(DurationType::Half));
    chord.notes_mut()[0].set_tie(Some(crate::notation::Tie::new(TieType::Stop)));
    chord.notes_mut()[1].set_tie(Some(crate::notation::Tie::new(TieType::Start)));
    let element = StreamElement::Chord(chord);
    let mut converter = Converter::new();
    converter.append_element(&element).unwrap();
    let text = converter.tree.str_of(converter.top);
    assert_eq!(text.split_whitespace().collect::<String>(), "<c'e'~g'>2");
}

#[test]
fn lyric_verses_align_with_attacks_skipping_rests_and_tied_continuations() {
    use crate::notation::{Lyric, Tie};
    let mut line = Stream::with_kind(StreamKind::Voice);
    let mut first = Note::from_name("C4")
        .unwrap()
        .with_duration(Duration::quarter());
    first.set_tie(Some(Tie::new(TieType::Start)));
    let mut last = first.clone();
    last.set_tie(Some(Tie::new(TieType::Stop)));
    first.lyrics_mut().push(Lyric::new("one"));
    line.insert(line.end_offset(), first);
    line.insert(line.end_offset(), last);
    line.insert(line.end_offset(), Rest::new(Duration::quarter()));
    let mut next = Note::from_name("E4")
        .unwrap()
        .with_duration(Duration::quarter());
    let mut second = Lyric::new("two");
    second.set_number(2);
    next.lyrics_mut().push(second);
    line.insert(line.end_offset(), next);
    let verses = stream_lyrics(&line);
    assert_eq!(verses.len(), 2);
    for ((number, lyrics), (expected, syllables)) in
        verses.iter().zip([(1, ["one", ""]), (2, ["", "two"])])
    {
        assert_eq!(*number, expected);
        assert_eq!(
            lyrics
                .iter()
                .map(|l| l.map(Lyric::text).unwrap_or_default())
                .collect::<Vec<_>>(),
            syllables
        );
    }
}

#[test]
fn a_cross_staff_grace_slur_keeps_both_endpoints_at_the_same_onset() {
    let mut score = Stream::with_kind(StreamKind::Score);
    for (staff, pitch, duration) in [
        (
            "Upper",
            "D5",
            Duration::from_type(DurationType::Eighth).grace_duration(),
        ),
        ("Lower", "C4", Duration::quarter()),
    ] {
        let mut part = Stream::with_kind(StreamKind::PartStaff);
        part.set_id(Some(staff.into()));
        part.insert(0.0, Note::from_name(pitch).unwrap().with_duration(duration));
        score.insert(0.0, part);
    }
    score.add_spanner(crate::spanner::Spanner::new(
        crate::spanner::SpannerKind::Slur,
        vec![0, 1],
    ));
    let mut converter = Converter::new();
    converter
        .load_score(&score, &LilyOptions::default())
        .unwrap();
    let [slur] = converter.cross_voice_slurs.as_slice() else {
        panic!("expected one cross-staff slur");
    };
    assert_eq!(slur.start_staff, "Upper");
    assert_eq!(slur.end_staff, "Lower");
    assert_eq!(slur.start_pitch.name_with_octave(), "D5");
    assert_eq!(slur.end_pitch.name_with_octave(), "C4");
    assert_eq!((slur.start_time, slur.end_time), (0.0, 0.0));
    assert_eq!(slur.start_grace.as_deref(), Some("8"));
    assert_eq!(slur.end_grace, None);
    assert_eq!(slur.end_duration, 1.0);
}

#[test]
fn slurs_missing_either_endpoint_do_not_emit_unpaired_marks() {
    use crate::spanner::{Spanner, SpannerKind};
    let mut line = Stream::with_kind(StreamKind::Voice);
    line.insert(line.end_offset(), Note::from_name("C4").unwrap());
    for positions in [vec![None, Some(0)], vec![Some(0), None]] {
        line.add_spanner(Spanner::with_unplaced(SpannerKind::Slur, positions));
    }
    let mut converter = Converter::new();
    converter.prepare_spanners(&line).unwrap();
    assert!(converter.marks.is_empty());
    assert!(converter.cross_voice_slurs.is_empty());
}

#[test]
fn key_commands_preserve_accidental_spelling_and_mode() {
    for (fifths, mode, expected) in [
        (-2, "major", r"\key bes \major"),
        (3, "minor", r"\key fis \minor"),
        (0, "dorian", r"\key d \dorian"),
    ] {
        let key = crate::key::KeySignature::new(fifths)
            .try_as_key(mode)
            .unwrap();
        assert_eq!(key_scheme(&key).trim(), expected);
    }
}

#[test]
fn closing_a_measure_emits_its_explicit_barline_only_once() {
    for (kind, sign) in [
        (BarlineType::Regular, "|"),
        (BarlineType::Dotted, ";"),
        (BarlineType::Heavy, "."),
        (BarlineType::HeavyLight, ".|"),
        (BarlineType::HeavyHeavy, ".."),
        (BarlineType::Tick, "'"),
        (BarlineType::Short, ","),
        (BarlineType::Double, "||"),
        (BarlineType::Final, "|."),
        (BarlineType::Dashed, "!"),
        (BarlineType::None, ""),
    ] {
        let mut measure = Stream::with_kind(StreamKind::Measure);
        let mut bar = crate::bar::Barline::default();
        bar.set_bar_type(kind);
        measure.set_right_barline(Some(bar));
        let mut converter = Converter::new();
        converter.current_measure = Some(&measure);
        let bar = converter.close_measure().unwrap();
        assert!(
            converter
                .tree
                .str_of(bar)
                .contains(&format!(r#"\bar "{sign}""#))
        );
        assert!(converter.close_measure().is_none());
    }
}

#[test]
fn lyric_gaps_preserve_an_unfinished_word_until_the_end_syllable() {
    use crate::notation::Lyric;

    let mut converter = Converter::new();
    let mut lyric = Lyric::new("mu");
    lyric.set_syllabic(Syllabic::Begin);
    assert_eq!(converter.lyric_text(Some(&lyric)), r#""mu" --"#);
    assert_eq!(converter.lyric_text(None).trim(), "_");
    assert!(converter.in_word);
    let mut end = Lyric::new("sic");
    end.set_syllabic(Syllabic::End);
    assert_eq!(converter.lyric_text(Some(&end)), r#""sic""#);
    assert!(!converter.in_word);
}

#[test]
fn triplet_closes_before_the_next_regular_note() {
    use crate::duration::{Tuplet, TupletType};

    let mut notes = Vec::new();
    for boundary in [Some(TupletType::Start), None, Some(TupletType::Stop)] {
        let mut tuplet = Tuplet::new(3, 2, DurationType::Eighth, 0);
        tuplet.set_tuplet_type(boundary);
        let mut duration = Duration::from_type(DurationType::Eighth);
        duration.set_tuplets(vec![tuplet]);
        let note = Note::from_name("C4").unwrap().with_duration(duration);
        notes.push(StreamElement::Note(note));
    }
    let next = Note::from_name("D4")
        .unwrap()
        .with_duration(Duration::quarter());
    notes.push(StreamElement::Note(next));
    let mut converter = Converter::new();
    for note in &notes {
        converter.append_element(note).unwrap();
    }
    let text = converter.tree.str_of(converter.top);
    assert_eq!(
        text.split_whitespace().collect::<Vec<_>>(),
        [
            r"\tuplet", "3/2", "{", "c'", "8", "c'", "8", "c'", "8", "}", "d'", "4"
        ]
    );
}

#[test]
fn pickup_uses_the_actual_span_even_when_it_is_shorter_than_a_thirty_second() {
    for (length, written) in [(0.5, r"\partial 32*4"), (1.0 / 12.0, r"\partial 1*1/48")] {
        let mut measure = Stream::with_kind(StreamKind::Measure);
        measure.set_padding_left(3.0 - length);
        measure.insert(0.0, Rest::new(Duration::new(length).unwrap()));
        let mut converter = Converter::new();
        let partial = converter.padding(&measure).unwrap().unwrap();
        assert_eq!(converter.tree.str_of(partial).trim(), written);
        measure.set_padding_left(0.0);
        assert!(converter.padding(&measure).unwrap().is_none());
    }
}

#[test]
fn a_complex_forward_is_one_exact_spacer_without_a_visible_rest_or_tie() {
    let mut rest = Rest::new(Duration::new(1.25).unwrap());
    rest.set_hidden(true);
    let mut converter = Converter::new();
    converter.append_rest(&rest).unwrap();
    let text = converter.tree.str_of(converter.top);
    let tokens = text.split_whitespace().collect::<Vec<_>>();
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0], "s");
    let ratio = tokens[1].strip_prefix("1*").unwrap();
    let (n, d) = ratio.split_once('/').unwrap();
    assert_eq!(
        n.parse::<u32>().unwrap() * 16,
        d.parse::<u32>().unwrap() * 5
    );
}

#[test]
fn harmony_markup_keeps_modified_degrees_and_the_fret_diagram_together() {
    use crate::chordsymbol::{ChordStepModification, ChordStepModificationType::*, ChordSymbol};
    let mut symbol = ChordSymbol::from_harmony(
        Pitch::from_name("C").unwrap(),
        "dominant-seventh",
        Some(Pitch::from_name("G").unwrap()),
        "7",
    )
    .unwrap();
    for (action, degree, alter) in [(Subtract, 5, 0), (Add, 9, -1), (Alter, 11, 1)] {
        symbol.add_chord_step_modification(
            ChordStepModification::new(action, degree, alter).unwrap(),
        );
    }
    symbol.set_frame("x;3;2;o;1;o;".into());
    let mut converter = Converter::new();
    converter
        .append_owned(symbol.into(), &Default::default())
        .unwrap();
    let text = converter.tree.str_of(converter.top);
    assert_eq!(
        text.split_whitespace().collect::<Vec<_>>().join(" "),
        r##"<>^\markup \center-column { "C7/G(omit5)(add♭9)(♯11)" \fret-diagram-terse #"x;3;2;o;1;o;" }"##
    );
}

#[test]
fn no_chord_uses_the_written_label_or_the_standard_abbreviation() {
    use crate::chordsymbol::ChordSymbol;
    for (label, expected) in [(None, "N.C."), (Some("tacet"), "tacet")] {
        let mut converter = Converter::new();
        let symbol = ChordSymbol::no_chord(label.map(String::from));
        converter
            .append_owned(symbol.into(), &Default::default())
            .unwrap();
        assert_eq!(
            converter.tree.str_of(converter.top).trim(),
            format!(r#"<>^\markup "{expected}""#)
        );
    }
}

fn written(stream: &Stream) -> String {
    let wrapped;
    let score = match stream.kind() {
        StreamKind::Score => stream,
        kind => {
            let mut part = stream.clone();
            if matches!(kind, StreamKind::Voice | StreamKind::Measure) {
                part = Stream::from_events(StreamKind::Part, vec![StreamEvent::new(0.0, part)]);
            }
            wrapped = Stream::from_events(StreamKind::Score, vec![StreamEvent::new(0.0, part)]);
            &wrapped
        }
    };
    to_lilypond_with_layout(score.clone(), &LilyOptions::default(), false).unwrap()
}

fn assert_in_order(text: &str, fragments: &[&str]) {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut rest = normalized.as_str();
    for fragment in fragments {
        rest = rest
            .split_once(fragment)
            .unwrap_or_else(|| panic!("missing {fragment:?} in {rest:?}"))
            .1;
    }
}

fn quarter(name: &str) -> Note {
    Note::from_name(name)
        .unwrap()
        .with_duration(Duration::quarter())
}

#[test]
fn voices_keep_independent_gaps_and_share_one_printed_dynamic() {
    use crate::dynamics::Dynamic;
    let mut measure = Stream::with_kind(StreamKind::Measure);
    let mut upper = Stream::with_kind(StreamKind::Voice);
    upper.set_id(Some("upper".into()));
    upper.insert(0.0, quarter("G4"));
    upper.insert(1.0, quarter("A4"));
    let mut lower = Stream::with_kind(StreamKind::Voice);
    lower.set_id(Some("lower".into()));
    lower.insert(0.0, Rest::new(Duration::quarter()));
    lower.insert(1.0, quarter("D4"));
    lower.insert(3.0, quarter("E4"));
    measure.insert(0.0, upper);
    measure.insert(0.0, lower);
    measure.insert(0.0, Dynamic::new("molto forte"));
    measure.insert(1.0, Dynamic::new("mf"));

    let text = written(&measure);
    assert_in_order(
        &text,
        &[
            "ossia-voice-upper",
            r"\voiceOne",
            "g' 4",
            r"\once \omit DynamicText <>\mf",
            "a' 4",
            "ossia-voice-lower",
            r"\voiceTwo",
            "r 4",
            r"\once \omit DynamicText <>\mf",
            "d' 4",
            "s1*65536/262144",
            "e' 4",
            r"\new Voice",
            "s1*65536/262144",
            r"<>\mf",
        ],
    );
    assert!(!text.contains("molto forte"));
    assert_eq!(text.matches(r"<>\mf").count(), 3);
    assert_eq!(text.matches(r"\omit DynamicText").count(), 2);
}

#[test]
fn a_single_named_voice_resets_polyphonic_rest_placement() {
    let mut voice = Stream::with_kind(StreamKind::Voice);
    voice.set_id(Some("solo".into()));
    voice.insert(0.0, quarter("F4"));
    let mut measure = Stream::with_kind(StreamKind::Measure);
    measure.insert(0.0, voice);
    let text = written(&measure);
    assert_in_order(
        &text,
        &[
            "ossia-voice-solo",
            r"\oneVoice",
            r"\revert Rest.staff-position",
            "f' 4",
        ],
    );
    assert!(!text.contains(r"\voiceOne"));

    measure.insert(0.0, TimeSignature::common());
    let with_meter = written(&measure);
    assert_in_order(
        &with_meter,
        &[
            "ossia-voice-solo",
            r"\oneVoice",
            r"\revert NoteColumn.horizontal-shift",
            "f' 4",
        ],
    );
}

#[test]
fn clef_and_key_changes_use_the_metadata_voice_at_their_written_offsets() {
    use crate::key::KeySignature;
    let mut measure = Stream::with_kind(StreamKind::Measure);
    measure.insert(0.0, Clef::from_string("G2", 0).unwrap());
    measure.insert(0.0, KeySignature::new(-2));
    measure.insert(0.0, TimeSignature::common());
    measure.insert(0.0, quarter("C4"));
    measure.insert(1.0, Clef::from_string("F4", 0).unwrap());
    measure.insert(1.0, KeySignature::new(1).try_as_key("minor").unwrap());
    measure.insert(1.0, quarter("E3"));
    let text = written(&measure);
    assert_in_order(
        &text,
        &[
            "c' 4",
            "e 4",
            r"\new Voice",
            r#"\clef "treble""#,
            r"\key bes \major",
            r"\time 4/4",
            "s1*65536/262144",
            r#"\clef "bass""#,
            r"\key e \minor",
        ],
    );
    assert_eq!(text.matches(r"\clef").count(), 2);
}

#[test]
fn leaving_free_meter_restores_the_signature_before_the_new_tempo() {
    let mut free = TimeSignature::common();
    free.set_symbol(Some("senza:".into()));
    let mut tempo = MetronomeMark::default();
    tempo.set_number(108.0);
    let mut converter = Converter::new();
    for element in [
        free.into(),
        TimeSignature::new(3, 4).unwrap().into(),
        tempo.into(),
    ] {
        converter
            .append_owned(element, &Default::default())
            .unwrap();
    }
    let text = converter.tree.str_of(converter.top);
    assert_in_order(
        &text,
        &[
            r"\cadenzaOn",
            r"\cadenzaOff",
            r"\undo \omit Staff.TimeSignature",
            r"\time 3/4",
            r"\tempo 4 = 108",
        ],
    );
}

#[test]
fn pedal_bounce_releases_before_reengaging_only_for_sustain() {
    use crate::spanner::{Pedal, PedalObject, PedalObjectKind, PedalType, Spanner, SpannerKind};
    use crate::stream::PedalBoundary;
    for (pedal_type, expected) in [(PedalType::Sustain, 2), (PedalType::Sostenuto, 1)] {
        let mut measure = Stream::with_kind(StreamKind::Measure);
        measure.insert(0.0, StreamElement::PedalBoundary(PedalBoundary::Start));
        measure.insert(0.0, quarter("D4"));
        measure.insert(1.0, PedalObject::new(PedalObjectKind::Bounce));
        measure.insert(1.0, quarter("G4"));
        measure.insert(2.0, StreamElement::PedalBoundary(PedalBoundary::Stop));
        let mut part = Stream::with_kind(StreamKind::Part);
        part.insert(0.0, measure);
        let mut score = Stream::with_kind(StreamKind::Score);
        score.insert(0.0, part);
        let mut span = Spanner::new(SpannerKind::PedalMark, vec![1, 2, 3]);
        span.set_pedal(Some(Pedal {
            pedal_type: Some(pedal_type),
            ..Default::default()
        }));
        score.add_spanner(span);
        let text = written(&score);
        assert_eq!(text.matches(r"\sustainOn").count(), expected, "{text}");
        assert_eq!(text.matches(r"\sustainOff").count(), expected);
        assert_eq!(
            text.contains(r"<>\sustainOff <>\sustainOn"),
            pedal_type == PedalType::Sustain
        );
    }
}

#[test]
fn same_voice_slur_attaches_to_the_first_piece_of_a_split_note() {
    use crate::spanner::{Spanner, SpannerKind};
    let mut duration = Duration::quarter();
    duration.add_duration_tuple(DurationType::Sixteenth, 0);
    let mut score = Stream::with_kind(StreamKind::Score);
    let mut part = Stream::with_kind(StreamKind::Part);
    part.insert(0.0, Note::from_name("C4").unwrap().with_duration(duration));
    part.insert(1.25, quarter("D4"));
    score.insert(0.0, part);
    score.add_spanner(Spanner::new(SpannerKind::Slur, vec![0, 1]));
    let text = written(&score);
    assert_in_order(&text, &["c' 4", "~", r"\=1(", "c' 16", "d' 4", r"\=1)"]);
    assert_eq!(text.matches(r"\=1(").count(), 1);
}

#[test]
fn braces_group_only_adjacent_staves_with_shared_barlines() {
    use crate::stream::{BarTogether, StaffGroup};
    for (indices, barlines, expected) in [
        (vec![0, 1], BarTogether::Yes, 1),
        (vec![0, 2], BarTogether::Yes, 0),
        (vec![0, 1], BarTogether::No, 0),
    ] {
        let mut score = Stream::with_kind(StreamKind::Score);
        for name in ["C5", "C3", "G4"] {
            let mut part = Stream::with_kind(StreamKind::Part);
            part.insert(0.0, quarter(name));
            score.insert(0.0, part);
        }
        let mut group = StaffGroup::new(indices);
        group.set_symbol(Some("brace")).unwrap();
        group.set_bar_together(Some(barlines));
        score.add_staff_group(group);
        let text = written(&score);
        assert_eq!(text.matches(r"\new PianoStaff").count(), expected, "{text}");
        assert_eq!(text.matches(r"\new Staff ").count(), 3);
        if expected == 1 {
            assert_in_order(&text, &[r"\new PianoStaff", "c'' 4", "c 4", ">>", "g' 4"]);
        }
    }
}

fn metered_part(lengths: &[f64], beats: u32) -> Stream {
    let mut part = Stream::with_kind(StreamKind::Part);
    for (index, length) in lengths.iter().enumerate() {
        let mut measure = Stream::with_kind(StreamKind::Measure);
        measure.set_number(index as i32 + 1);
        if index == 0 {
            measure.insert(0.0, TimeSignature::new(beats, 4).unwrap());
        }
        measure.insert(0.0, Rest::new(Duration::new(*length).unwrap()));
        part.insert(part.end_offset(), measure);
    }
    part
}

#[test]
fn overfull_bar_uses_the_longest_staff_and_restores_the_printed_meter() {
    let upper = metered_part(&[4.0, 5.0, 4.0], 4);
    let lower = metered_part(&[4.0, 4.0, 4.0], 4);
    let mut converter = Converter::new();
    converter
        .prepare_irregular_measures(&[&upper, &lower])
        .unwrap();
    let plan = |measure: &Stream| {
        converter
            .irregular_measures
            .get(&(measure as *const Stream as usize))
            .map(|(m, p)| (m.as_deref(), *p))
    };
    for (part, padding) in [(&upper, 0.0), (&lower, 1.0)] {
        let bars = part.measures();
        assert_eq!(plan(bars[0]), None);
        assert_eq!(plan(bars[1]), Some((Some("5/4"), padding)));
        assert_eq!(plan(bars[2]), Some((Some("4/4"), 0.0)));
    }
}

#[test]
fn timing_overrides_leave_opening_meter_and_polymeter_intact() {
    for (first, second) in [
        (metered_part(&[5.0, 4.0], 4), metered_part(&[4.0, 4.0], 4)),
        (metered_part(&[4.0, 5.0], 4), metered_part(&[3.0, 3.0], 3)),
    ] {
        let mut converter = Converter::new();
        converter
            .prepare_irregular_measures(&[&first, &second])
            .unwrap();
        assert!(converter.irregular_measures.is_empty());
    }
}

#[test]
fn title_and_subtitle_are_written_once_above_the_score() {
    let mut metadata = Metadata::new();
    metadata.add_text("title", "Nocturne");
    metadata.add_text("movementName", "I");
    metadata.add_text("alternativeTitle", "Evening");
    let mut score = Stream::with_kind(StreamKind::Score);
    score.set_metadata(Some(metadata));
    score.insert(0.0, metered_part(&[4.0], 4));
    let text = written(&score);
    assert_in_order(
        &text,
        &[
            r"\header",
            r#"title = "Nocturne""#,
            r#"subtitle = "Evening""#,
            r"\score",
        ],
    );
    assert_eq!(text.matches("Nocturne").count(), 1);
}

#[test]
fn attached_lyrics_keep_separate_verses_and_skip_missing_chord_syllables() {
    use crate::notation::Lyric;
    let mut first = quarter("C4");
    let mut sung = Lyric::new("sun");
    sung.set_syllabic(Syllabic::Begin);
    first.lyrics_mut().push(sung);
    let mut other = Lyric::new("day");
    other.set_number(2);
    first.lyrics_mut().push(other);
    let mut second = quarter("F4");
    let mut end = Lyric::new("rise");
    end.set_syllabic(Syllabic::End);
    second.lyrics_mut().push(end);
    let mut chord = Chord::new(vec![second, quarter("A4")]);
    chord.set_duration(Duration::quarter());
    let mut part = Stream::with_kind(StreamKind::Part);
    part.insert(0.0, first);
    part.insert(1.0, chord);
    let text = written(&part);
    assert_eq!(
        text.matches(r"\set ignoreMelismata = ##t").count(),
        2,
        "{text}"
    );
    assert_in_order(&text, &[r#""sun" --"#, r#""rise""#, r#""day""#, "_"]);
}

#[test]
fn unmarked_triplet_scales_the_written_duration_exactly_once() {
    use crate::duration::Tuplet;
    let mut duration = Duration::from_type(DurationType::Eighth);
    duration.set_tuplets(vec![Tuplet::new(3, 2, DurationType::Eighth, 0)]);
    let mut converter = Converter::new();
    converter
        .append_note(&Note::from_name("A4").unwrap().with_duration(duration))
        .unwrap();
    let text = converter.tree.str_of(converter.top);
    assert_eq!(text.split_whitespace().collect::<Vec<_>>(), ["a'", "8*2/3"]);
}

#[test]
fn hidden_notes_keep_duration_without_leaking_color_or_accidental_marks() {
    let mut pitch = Pitch::from_name("C~4").unwrap();
    pitch
        .written_accidental_mut()
        .unwrap()
        .set_display_style("parentheses")
        .unwrap();
    let mut note = Note::from_pitch(pitch).with_duration(Duration::quarter());
    note.set_color(Some("red".into()));
    for hidden in [false, true] {
        note.set_hidden(hidden);
        let mut converter = Converter::new();
        converter.append_note(&note).unwrap();
        let text = converter.tree.str_of(converter.top);
        if hidden {
            assert_eq!(
                text.split_whitespace().collect::<Vec<_>>(),
                [r"\once", r"\hideNotes", "cih'", "4"]
            );
        } else {
            assert_in_order(
                &text,
                &[
                    r#"\override NoteHead.color = "red""#,
                    r#"\override Stem.color = "red""#,
                    "cih'",
                    "?",
                    "4",
                ],
            );
        }
    }
}

#[test]
fn explicit_beams_and_stems_survive_a_chord_to_note_transition() {
    use crate::articulations::{Articulation, ArticulationKind};
    let mut converter = Converter::new();
    let eighth = Duration::from_type(DurationType::Eighth);
    let mut chord = Chord::new(vec![quarter("C4"), quarter("G4")]);
    chord.set_duration(eighth.clone());
    chord.set_stem_direction(StemDirection::Up);
    let mut beams = Beams::new();
    beams.beams_mut().push(Beam::Start);
    chord.set_beams(beams);
    converter.append_chord(&chord, chord.duration()).unwrap();
    for (name, kind) in [("D4", Beam::Continue), ("E4", Beam::Stop)] {
        let mut note = Note::from_name(name).unwrap().with_duration(eighth.clone());
        let mut beams = Beams::new();
        beams.beams_mut().push(kind);
        note.set_beams(beams);
        note.set_stem_direction(StemDirection::Down);
        note.articulations_mut()
            .push(Articulation::of_kind(ArticulationKind::Staccato));
        converter.append_note(&note).unwrap();
    }
    let text = converter.tree.str_of(converter.top);
    assert_eq!(text.matches("stemLeftBeamCount = #1").count(), 2, "{text}");
    assert_eq!(text.matches("stemRightBeamCount = #1").count(), 2);
    assert_in_order(
        &text,
        &[
            "Stem.direction = #UP",
            "[",
            "Stem.direction = #DOWN",
            "d' 8",
            r"\staccato",
            "e' 8",
            "]",
            r"\staccato",
        ],
    );
}

#[test]
fn ignoring_page_breaks_keeps_the_single_line_staff() {
    use crate::layout::{Layout, StaffLayout};
    let mut score = Stream::with_kind(StreamKind::Score);
    score.insert(0.0, StreamElement::Layout(Layout::Score(Box::default())));
    let mut part = Stream::with_kind(StreamKind::Part);
    let mut measure = Stream::with_kind(StreamKind::Measure);
    measure.insert(0.0, StreamElement::Layout(Layout::Page(Default::default())));
    measure.insert(
        0.0,
        StreamElement::Layout(Layout::Staff(StaffLayout {
            staff_lines: Some(1),
            ..Default::default()
        })),
    );
    measure.insert(0.0, quarter("B4"));
    part.insert(0.0, measure);
    score.insert(0.0, part);
    for ignore in [false, true] {
        let text = to_lilypond_with_layout(score.clone(), &LilyOptions::default(), ignore).unwrap();
        assert_eq!(text.matches(r"\new Staff ").count(), 1);
        assert!(text.contains(r"\override StaffSymbol.line-count = #1"));
        assert_eq!(text.contains(r"\pageBreak"), !ignore);
        assert_eq!(
            text.contains("page-breaking = #ly:minimal-breaking"),
            !ignore
        );
    }
}

#[test]
fn a_late_cross_staff_slur_uses_a_silent_voice_for_the_exact_gap() {
    use crate::notation::Placement;
    use crate::spanner::{Spanner, SpannerKind};
    let mut score = Stream::with_kind(StreamKind::Score);
    for (staff, pitch, at) in [("Upper", "E5", 1.0), ("Lower", "G3", 3.0)] {
        let mut part = Stream::with_kind(StreamKind::PartStaff);
        part.set_id(Some(staff.into()));
        part.insert(at, quarter(pitch));
        score.insert(0.0, part);
    }
    let mut slur = Spanner::new(SpannerKind::Slur, vec![0, 1]);
    slur.set_placement(Some(Placement::Below));
    score.add_spanner(slur);
    let text = written(&score);
    assert_in_order(
        &text,
        &[
            r"\context Staff = Upper",
            r#"\remove "Note_performer""#,
            r"\hideNotes",
            r"\slurDown",
            "s1*65536/262144",
            r"e''1*131072/262144\=1 (",
            r"\change Staff = Lower",
            r"g1*65536/262144\=1 )",
        ],
    );
    assert_eq!(text.matches(r"\=1").count(), 2);
}

#[test]
fn two_slurs_can_share_a_middle_attack_after_a_grace_note() {
    use crate::spanner::{Spanner, SpannerKind};
    let mut score = Stream::with_kind(StreamKind::Score);
    let mut part = Stream::with_kind(StreamKind::Part);
    let grace = Duration::from_type(DurationType::Eighth).grace_duration();
    part.insert(0.0, Note::from_name("C4").unwrap().with_duration(grace));
    part.insert(0.0, quarter("D4"));
    part.insert(1.0, quarter("E4"));
    score.insert(0.0, part);
    score.add_spanner(Spanner::new(SpannerKind::Slur, vec![0, 1]));
    score.add_spanner(Spanner::new(SpannerKind::Slur, vec![1, 2]));
    assert_in_order(
        &written(&score),
        &[
            "c' 8", r"\=1(", "}", "d' 4", r"\=1)", r"\=2(", "e' 4", r"\=2)",
        ],
    );
}

#[test]
fn a_chord_without_a_kind_label_uses_the_flat_root_and_slash_bass() {
    let chord = crate::chordsymbol::ChordSymbol::from_harmony(
        Pitch::from_name("B-").unwrap(),
        "minor",
        Some(Pitch::from_name("D-").unwrap()),
        "",
    )
    .unwrap();
    let mut converter = Converter::new();
    converter
        .append_owned(chord.into(), &Default::default())
        .unwrap();
    assert_eq!(
        converter.tree.str_of(converter.top).trim(),
        r#"<>^\markup "Bbm/Db""#
    );
}

#[test]
fn a_final_beamed_chord_closes_the_group_and_keeps_its_marks() {
    use crate::expressions::{ArpeggioType, Fermata};
    let mut part = Stream::with_kind(StreamKind::Part);
    for (at, names, beam) in [
        (0.0, ["C4", "E4"], Beam::Start),
        (0.5, ["B3", "D4"], Beam::Continue),
        (1.0, ["D4", "F4"], Beam::Continue),
    ] {
        let mut chord = Chord::new(names.map(quarter).to_vec());
        chord.set_duration(Duration::from_type(DurationType::Eighth));
        let mut beams = Beams::new();
        beams.beams_mut().push(beam);
        chord.set_beams(beams);
        if at == 1.0 {
            chord.expressions_mut().extend([
                Expression::Arpeggio(ArpeggioType::Normal),
                Expression::Fermata(Fermata::new()),
            ]);
        }
        part.insert(at, chord);
    }
    let text = written(&part);
    assert_in_order(
        &text,
        &[
            "c'",
            "e'",
            "8",
            "[",
            "b",
            "d'",
            "8",
            "d'",
            "f'",
            "8",
            "]",
            r"\arpeggio",
            r"\fermata",
        ],
    );
    assert_eq!(text.matches('[').count(), 1);
    assert_eq!(text.matches(']').count(), 1);
}

#[test]
fn an_unfinished_alternative_does_not_swallow_the_repeat_end() {
    use crate::bar::{Barline, Ending};
    for (interrupted, last) in [
        (false, None),
        (false, Some(Ending::new(vec![2], true, false))),
        (true, Some(Ending::new(vec![2], true, true))),
    ] {
        let mut part = Stream::with_kind(StreamKind::Part);
        let mut start = Stream::with_kind(StreamKind::Measure);
        start.insert(0.0, quarter("C4"));
        let mut first = Stream::with_kind(StreamKind::Measure);
        first.insert(0.0, quarter("D4"));
        if interrupted {
            start.set_ending(Some(Ending::new(vec![1], true, false)));
        }
        first.set_ending(Some(Ending::new(vec![1], !interrupted, true)));
        first.set_right_barline(Some(Barline::repeat(RepeatDirection::End, None)));
        let mut next = Stream::with_kind(StreamKind::Measure);
        next.insert(0.0, quarter("E4"));
        next.set_ending(last);
        part.insert(0.0, start);
        if interrupted {
            let mut gap = Stream::with_kind(StreamKind::Measure);
            gap.insert(0.0, quarter("G4"));
            part.insert(1.0, gap);
        }
        part.insert(part.end_offset(), first);
        part.insert(part.end_offset(), next);
        let text = written(&part);
        assert!(!text.contains(r"\alternative"));
        assert_in_order(&text, &[r"\repeat volta 2", "c' 4", "d' 4", "}", "e' 4"]);
    }
}

#[test]
fn split_rests_keep_their_position_when_only_upper_voices_rest() {
    let mut measure = Stream::with_kind(StreamKind::Measure);
    for id in ["one", "two", "three"] {
        let mut voice = Stream::with_kind(StreamKind::Voice);
        voice.set_id(Some(id.into()));
        if id == "two" {
            let mut hidden = Rest::new(Duration::new(1.25).unwrap());
            hidden.set_hidden(true);
            voice.insert(0.0, hidden);
        } else {
            voice.insert(0.0, Rest::new(Duration::new(1.25).unwrap()));
        }
        measure.insert(0.0, voice);
    }
    let text = written(&measure);
    let positions: Vec<_> = text
        .split(r"\once \override Rest.staff-position = ")
        .skip(1)
        .map(|suffix| suffix.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(positions.len(), 4, "{text}");
    assert_eq!(positions[0], positions[1]);
    assert_eq!(positions[2], positions[3]);
    assert_ne!(positions[0], positions[2]);
    assert_eq!(text.matches("Rest.direction = #DOWN").count(), 1);
    assert_in_order(
        &text,
        &[
            r"\voiceOne",
            "r 4",
            "r 16",
            r"\voiceTwo",
            "s 4 s 16",
            r"\voiceThree",
            "Rest.direction = #DOWN",
            "r 4",
            "r 16",
        ],
    );
}

#[test]
fn unpitched_attacks_leave_a_gap_in_the_lyric_line() {
    use crate::notation::Lyric;
    let mut voice = Stream::with_kind(StreamKind::Voice);
    voice.insert(
        0.0,
        StreamElement::Unpitched(crate::percussion::Unpitched::new()),
    );
    let mut sung = quarter("C4");
    sung.lyrics_mut().push(Lyric::new("sing"));
    voice.insert(1.0, sung);
    let verses = stream_lyrics(&voice);
    assert_eq!(verses.len(), 1);
    assert_eq!(
        verses[0]
            .1
            .iter()
            .map(|l| l.map(Lyric::text))
            .collect::<Vec<_>>(),
        [None, Some("sing".to_string())]
    );
}

#[test]
fn only_normal_arpeggios_emit_the_plain_arpeggio_command() {
    use crate::expressions::ArpeggioType;
    let marks = [Expression::Arpeggio(ArpeggioType::NonArpeggio)];
    assert!(post_events(None, &marks).is_empty());
}

#[test]
fn partial_beams_add_only_to_the_side_of_the_hook() {
    for (hook, left, right) in [(Beam::BackwardHook, 2, 1), (Beam::ForwardHook, 1, 2)] {
        let mut beams = Beams::new();
        beams.beams_mut().extend([Beam::Continue, hook]);
        let mut converter = Converter::new();
        converter.beam_code(&beams).unwrap();
        let text = converter.tree.str_of(converter.top);
        assert_in_order(
            &text,
            &[
                &format!(r"\set stemLeftBeamCount = #{left}"),
                &format!(r"\set stemRightBeamCount = #{right}"),
            ],
        );
    }
}

#[test]
fn an_unclosed_tuplet_reports_a_notation_error_when_finishing_the_score() {
    use crate::duration::{Tuplet, TupletType};
    let mut tuplet = Tuplet::new(3, 2, DurationType::Eighth, 0);
    tuplet.set_tuplet_type(Some(TupletType::Start));
    let mut duration = Duration::from_type(DurationType::Eighth);
    duration.set_tuplets(vec![tuplet]);
    let mut part = Stream::with_kind(StreamKind::Part);
    part.insert(0.0, Note::from_name("C4").unwrap().with_duration(duration));
    let mut score = Stream::with_kind(StreamKind::Score);
    score.insert(0.0, part);
    let error = to_lilypond_with_layout(score, &LilyOptions::default(), false).unwrap_err();
    assert!(
        matches!(error, Error::Notation(message) if message.contains("tuplet opened and never closed"))
    );
}

#[test]
fn same_beat_grace_slurs_align_the_two_staves_inside_one_silent_grace_group() {
    use crate::notation::Placement;
    use crate::spanner::{Spanner, SpannerKind};

    for (line, command) in [("dotted", r"\slurDotted"), ("dashed", r"\slurDashed")] {
        let mut score = Stream::with_kind(StreamKind::Score);
        for (staff, pitches, kind) in [
            ("Upper", &["B4", "D5"][..], DurationType::Eighth),
            ("Lower", &["G3"][..], DurationType::Sixteenth),
        ] {
            let mut part = Stream::with_kind(StreamKind::PartStaff);
            part.set_id(Some(staff.into()));
            for pitch in pitches {
                let duration = Duration::from_type(kind).grace_duration();
                part.insert(0.0, Note::from_name(pitch).unwrap().with_duration(duration));
            }
            score.insert(0.0, part);
        }
        let mut slur = Spanner::new(SpannerKind::Slur, vec![1, 2]);
        slur.set_placement(Some(Placement::Above));
        slur.set_line_type(Some(line.into()));
        score.add_spanner(slur);
        let text = written(&score);
        assert_in_order(
            &text,
            &[
                r#"\remove "Note_performer""#,
                r"\slurUp",
                command,
                r"\grace { s1*32768/262144 d''1*16384/262144\=1 ( \change Staff = Lower g1*16384/262144\=1 ) }",
            ],
        );
        assert_eq!(text.matches(r"\=1").count(), 2);
    }
}

#[test]
fn fractional_skips_convert_quarter_lengths_to_whole_note_multipliers() {
    assert_eq!(scaled_duration(1.0 / 3.0).unwrap(), "1*1/12");
    assert_eq!(scaled_duration(5.0 / 7.0).unwrap(), "1*5/28");
    assert!(scaled_duration(FloatType::NAN).is_err());
}

#[test]
fn hooks_on_sixteenths_share_one_pair_of_beam_brackets() {
    let mut converter = Converter::new();
    for (name, levels) in [
        ("C4", [Beam::Start, Beam::ForwardHook]),
        ("D4", [Beam::Stop, Beam::BackwardHook]),
    ] {
        let mut beams = Beams::new();
        beams.beams_mut().extend(levels);
        let mut note = Note::from_name(name)
            .unwrap()
            .with_duration(Duration::from_type(DurationType::Sixteenth));
        note.set_beams(beams);
        converter.append_note(&note).unwrap();
    }
    let text = converter.tree.str_of(converter.top);
    assert_in_order(
        &text,
        &[
            r"\set stemRightBeamCount = #2",
            "c' 16 [",
            r"\set stemLeftBeamCount = #2",
            "d' 16 ]",
        ],
    );
    assert_eq!(text.matches('[').count(), 1);
    assert_eq!(text.matches(']').count(), 1);
}

#[test]
fn timing_changes_are_abandoned_for_misaligned_or_unrepresentable_bars() {
    let upper = metered_part(&[4.0, 5.0, 4.0], 4);
    let mut renumbered = metered_part(&[4.0, 4.0], 4);
    let mut last = Stream::with_kind(StreamKind::Measure);
    last.set_number(4);
    last.insert(0.0, Rest::new(Duration::new(4.0).unwrap()));
    renumbered.insert(8.0, last);
    for lower in [
        renumbered,
        metered_part(&[4.0, 4.0], 4),
        metered_part(&[4.0, 16.0 / 3.0, 4.0], 4),
    ] {
        let mut converter = Converter::new();
        converter
            .prepare_irregular_measures(&[&upper, &lower])
            .unwrap();
        assert!(converter.irregular_measures.is_empty());
    }
}

#[test]
fn octave_clefs_and_soprano_use_distinct_engraving_names() {
    for (name, shift, expected) in [
        ("G2", 1, "treble^8"),
        ("F4", -1, "bass_8"),
        ("C1", 0, "soprano"),
    ] {
        let clef = Clef::from_string(name, shift).unwrap();
        assert_eq!(clef_scheme(&clef).trim(), format!(r#"\clef "{expected}""#));
    }
}

#[test]
fn tab_and_absent_clefs_do_not_introduce_a_pitched_clef() {
    for sign in ["TAB", "none"] {
        let clef = Clef::from_string(sign, 0).unwrap();
        assert_eq!(clef_scheme(&clef).trim(), r#"\clef """#, "{sign}");
    }
}

#[test]
fn staccato_variants_emit_one_distinct_mark_on_notes_and_chords() {
    use crate::articulations::{Articulation, ArticulationKind};
    for kind in [ArticulationKind::Spiccato, ArticulationKind::Staccatissimo] {
        let mut converter = Converter::new();
        let mut note = quarter("C4");
        note.articulations_mut().push(Articulation::of_kind(kind));
        let mut chord = Chord::new(vec![quarter("D4"), quarter("F4")]);
        chord.set_duration(Duration::quarter());
        chord
            .articulations_mut()
            .extend([kind, ArticulationKind::Staccato].map(Articulation::of_kind));
        converter.append_note(&note).unwrap();
        converter.append_chord(&chord, chord.duration()).unwrap();
        let text = converter.tree.str_of(converter.top);
        let mark = if kind == ArticulationKind::Staccatissimo {
            r"\staccatissimo"
        } else {
            r"\staccato"
        };
        assert_in_order(&text, &["c' 4", mark, "d'", "f'", mark]);
        assert_eq!(text.matches(r"\staccat").count(), 2);
    }
}

#[test]
fn polyphonic_rests_clear_sounding_chord_tones_according_to_glyph_height() {
    for (kind, position) in [
        (DurationType::Half, 6),
        (DurationType::Quarter, 12),
        (DurationType::ThirtySecond, 16),
        (DurationType::SixtyFourth, 18),
        (DurationType::HundredTwentyEighth, 20),
        (DurationType::TwoHundredFiftySixth, 24),
    ] {
        let mut measure = Stream::with_kind(StreamKind::Measure);
        let mut rests = Stream::with_kind(StreamKind::Voice);
        rests.insert(0.0, Rest::new(Duration::from_type(kind)));
        let mut middle = Stream::with_kind(StreamKind::Voice);
        middle.insert(0.0, quarter("B4"));
        middle.insert(1.0, quarter("G5"));
        let mut harmony = Stream::with_kind(StreamKind::Voice);
        let mut chord = Chord::new(vec![quarter("G4"), quarter("D5")]);
        chord.set_duration(Duration::quarter());
        harmony.insert(0.0, chord);
        for voice in [rests, middle, harmony] {
            measure.insert(0.0, voice);
        }
        let text = written(&measure);
        let actual = text
            .split_once("Rest.staff-position = #")
            .unwrap()
            .1
            .split_whitespace()
            .next()
            .unwrap();
        assert_eq!(actual, position.to_string(), "{kind:?}: {text}");
    }
}

#[test]
fn fifth_and_sixth_voices_reuse_stem_directions_with_extra_horizontal_space() {
    let mut measure = Stream::with_kind(StreamKind::Measure);
    for pitch in ["B4", "A4", "G4", "F4", "E4", "D4"] {
        let mut voice = Stream::with_kind(StreamKind::Voice);
        voice.insert(0.0, quarter(pitch));
        measure.insert(0.0, voice);
    }
    assert_in_order(
        &written(&measure),
        &[
            r"\voiceFour",
            "f' 4",
            r"\voiceOne",
            "NoteColumn.horizontal-shift = #2",
            "e' 4",
            r"\voiceTwo",
            "NoteColumn.horizontal-shift = #2",
            "d' 4",
        ],
    );
}

#[test]
fn complete_peer_anchors_short_bars_without_changing_the_meter() {
    let full = metered_part(&[3.0, 3.0, 3.0, 3.0], 3);
    let short = metered_part(&[3.0, 1.5, 2.0, 3.0], 3);
    let mut converter = Converter::new();
    converter
        .prepare_irregular_measures(&[&full, &short])
        .unwrap();
    for (bar, gap) in [(1, 1.5), (2, 1.0)] {
        let key = short.measures()[bar] as *const Stream as usize;
        assert_eq!(converter.irregular_measures.get(&key), Some(&(None, gap)));
    }
}

#[test]
fn short_bar_can_share_the_restored_meter_after_an_overfull_bar() {
    let upper = metered_part(&[4.0, 5.0, 4.0], 4);
    let lower = metered_part(&[4.0, 4.0, 3.5], 4);
    let mut converter = Converter::new();
    assert!(
        converter
            .prepare_irregular_measures(&[&upper, &lower])
            .unwrap()
    );
    let key = lower.measures()[2] as *const Stream as usize;
    assert_eq!(
        converter.irregular_measures.get(&key),
        Some(&(Some("4/4".into()), 0.5))
    );
}

#[test]
fn no_inferred_padding_for_opening_or_unconfirmed_short_bars() {
    for (a, b) in [
        ([1.0, 3.0], [3.0, 3.0]),
        ([3.0, 1.0], [3.0, 2.0]),
        ([3.0, 1.0], [3.0, 1.0]),
    ] {
        let upper = metered_part(&a, 3);
        let lower = metered_part(&b, 3);
        let mut converter = Converter::new();
        converter
            .prepare_irregular_measures(&[&upper, &lower])
            .unwrap();
        assert!(converter.irregular_measures.is_empty());
    }
}

#[test]
fn a_complete_bar_does_not_resync_parts_after_an_ambiguous_pickup() {
    let upper = metered_part(&[1.0, 3.0, 3.0], 3);
    let lower = metered_part(&[2.0, 2.0, 3.0], 3);
    let mut converter = Converter::new();
    converter
        .prepare_irregular_measures(&[&upper, &lower])
        .unwrap();
    assert!(converter.irregular_measures.is_empty());
}

#[test]
fn unrelated_fragments_do_not_establish_a_common_bar_grid() {
    let upper = metered_part(&[3.0, 3.0, 1.0, 3.0], 3);
    let lower = metered_part(&[3.0, 2.0, 2.0, 3.0], 3);
    let mut converter = Converter::new();
    converter
        .prepare_irregular_measures(&[&upper, &lower])
        .unwrap();
    assert!(converter.irregular_measures.is_empty());
}

#[test]
fn implicit_and_suffixed_fragments_do_not_claim_the_rest_of_a_bar() {
    for implicit in [true, false] {
        let upper = metered_part(&[3.0, 3.0, 3.0], 3);
        let mut lower = metered_part(&[3.0], 3);
        let mut fragment = Stream::with_kind(StreamKind::Measure);
        fragment.set_number(2);
        fragment.set_number_hidden(implicit);
        if !implicit {
            fragment.set_number_suffix(Some("a".into()));
        }
        fragment.insert(0.0, quarter("C4"));
        lower.insert(3.0, fragment);
        let mut last = Stream::with_kind(StreamKind::Measure);
        last.set_number(3);
        last.insert(0.0, Rest::new(Duration::new(3.0).unwrap()));
        lower.insert(4.0, last);
        let mut converter = Converter::new();
        assert!(
            !converter
                .prepare_irregular_measures(&[&upper, &lower])
                .unwrap()
        );
        assert!(converter.irregular_measures.is_empty());
    }
}

#[test]
fn sustain_uses_one_continuous_voice_and_the_original_direction_grid() {
    let xml = r#"<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
      <part id="P1"><measure number="1">
        <attributes><divisions>100000</divisions><time><beats>1</beats><beat-type>4</beat-type></time></attributes>
        <direction><direction-type><pedal type="start"/></direction-type><offset>12347</offset></direction>
        <note><rest/><duration>100000</duration><type>quarter</type></note>
      </measure><measure number="2">
        <note><rest/><duration>100000</duration><type>quarter</type></note>
      </measure><measure number="3">
        <direction><direction-type><pedal type="stop"/></direction-type><offset>99999</offset></direction>
        <note><rest/><duration>100000</duration><type>quarter</type></note>
      </measure></part></score-partwise>"#;
    let text = crate::convert(xml, crate::Options::default()).unwrap();
    let voice = r#"\context Voice = "ossia-directions-0""#;
    assert_in_order(
        &text,
        &[
            voice,
            "s4*12347/100000",
            r"\sustainOn",
            "s4*87653/100000",
            voice,
            "s4*100000/100000",
            voice,
            "s4*99999/100000",
            r"\sustainOff",
        ],
    );
}

#[test]
fn hidden_time_signatures_emit_once_omit() {
    let xml = r#"<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
      <part id="P1"><measure number="1">
        <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note>
      </measure><measure number="2">
        <attributes><time print-object="no"><beats>5</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note>
        <forward><duration>1</duration></forward>
      </measure><measure number="3">
        <attributes><time print-object="no"><beats>4</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note>
      </measure></part></score-partwise>"#;
    let text = crate::convert(xml, crate::Options::default()).unwrap();
    assert_in_order(
        &text,
        &[
            r"\time 4/4",
            r"\once \omit Staff.TimeSignature \time 5/4",
            r"\once \omit Staff.TimeSignature \time 4/4",
        ],
    );
}

#[test]
fn staccato_preserves_explicit_placement_on_notes_and_chords() {
    use crate::articulations::{Articulation, ArticulationKind};
    let mut converter = Converter::new();
    let mut note = quarter("C4");
    let mut dot = Articulation::of_kind(ArticulationKind::Staccato);
    dot.set_placement(Some("above".into()));
    note.articulations_mut().push(dot.clone());
    let mut chord = Chord::new(vec![quarter("D5"), quarter("F5")]);
    chord.set_duration(Duration::quarter());
    dot.set_placement(Some("below".into()));
    chord.articulations_mut().push(dot);
    converter.append_note(&note).unwrap();
    converter.append_chord(&chord, chord.duration()).unwrap();
    assert_in_order(
        &converter.tree.str_of(converter.top),
        &[r"^\staccato", r"_\staccato"],
    );
}

#[test]
fn staccato_in_spacer_groups_is_portable_without_changing_voice_style() {
    use crate::articulations::{Articulation, ArticulationKind};
    for (hidden, placed, expected) in [
        (true, None, true),
        (false, None, false),
        (true, Some("below"), false),
    ] {
        let mut bar = Stream::with_kind(StreamKind::Measure);
        let mut voice = Stream::with_kind(StreamKind::Voice);
        let mut note = quarter("C4");
        let mut dot = Articulation::of_kind(ArticulationKind::Staccato);
        dot.set_placement(placed.map(String::from));
        note.articulations_mut().push(dot);
        voice.insert(0., note);
        let mut spare = Stream::with_kind(StreamKind::Voice);
        let mut rest = Rest::new(Duration::quarter());
        rest.set_hidden(hidden);
        spare.insert(0., rest);
        bar.insert(0., voice);
        bar.insert(0., spare);
        let text = written(&bar);
        assert!(text.contains(r"\voiceOne") && text.contains(r"\voiceTwo"));
        assert_eq!(
            text.contains(r"-\tweak direction #ly:script-interface::calc-direction \staccato"),
            expected,
            "{text}"
        );
        assert_eq!(text.contains(r"_\staccato"), placed.is_some());
    }
}

#[test]
fn staccato_on_a_chord_keeps_polyphonic_direction_for_real_or_cross_staff_siblings() {
    use crate::articulations::{Articulation, ArticulationKind};
    for (real, incoming) in [(false, false), (true, false), (false, true)] {
        let mut bar = Stream::with_kind(StreamKind::Measure);
        bar.receives_cross_staff_notes = incoming;
        let mut voice = Stream::with_kind(StreamKind::Voice);
        let mut chord = Chord::new(vec![quarter("C4"), quarter("E4")]);
        chord.set_duration(Duration::quarter());
        chord
            .articulations_mut()
            .push(Articulation::of_kind(ArticulationKind::Staccato));
        voice.insert(0., chord);
        let mut spare = Stream::with_kind(StreamKind::Voice);
        let mut rest = Rest::new(Duration::quarter());
        rest.set_hidden(true);
        spare.insert(0., rest);
        if real {
            spare.insert(1., quarter("G3"));
        }
        bar.insert(0., voice);
        bar.insert(0., spare);
        let text = written(&bar);
        assert!(text.contains(r"\staccato"));
        assert_eq!(
            text.contains("calc-direction"),
            !real && !incoming,
            "{text}"
        );
    }
}
