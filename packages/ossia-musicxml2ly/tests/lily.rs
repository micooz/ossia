use super::*;
use crate::duration::DurationType;

#[test]
fn escapes_quotes_and_backslashes_in_lilypond_strings() {
    assert_eq!(string_literal(r#"A "B" \ C♯"#), r#""A \"B\" \\ C♯""#);
}

#[test]
fn spells_accidentals_and_octaves_in_absolute_pitch() {
    for (name, expected) in [
        ("B-1", "bes,,"),
        ("C3", "c"),
        ("F#4", "fis'"),
        ("G##5", "gisis''"),
    ] {
        let pitch = Pitch::from_name(name).unwrap();
        assert_eq!(base_name(&pitch) + &octave_marks(&pitch).unwrap(), expected);
    }
    assert!(octave_marks(&Pitch::from_name("C").unwrap()).is_err());
}

#[test]
fn duration_numbers_keep_dots_separate_from_the_base_value() {
    for (kind, dots, expected) in [
        (DurationType::Sixteenth, 2, "16"),
        (DurationType::Breve, 1, r"\breve"),
        (DurationType::Longa, 0, r"\longa"),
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
        assert!(matches!(error, Error::Notation(_)));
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
    let mut stream = Stream::default();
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
    let text = to_lilypond_with_layout(&measure, &LilyOptions::default(), false).unwrap();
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

    let text = to_lilypond_with_layout(&part, &LilyOptions::default(), false).unwrap();
    assert_eq!(text.matches(r"\repeat").count(), 1);
    assert_eq!(text.matches(r"\alternative").count(), 1);
    let mut rest = text.as_str();
    for token in [
        r"\repeat volta 3",
        "c' 1",
        r"\alternative",
        r"\volta #'(1 2)",
        "d' 1",
        r"\volta 3",
        "e' 1",
    ] {
        rest = rest
            .split_once(token)
            .unwrap_or_else(|| panic!("missing {token} in {rest}"))
            .1;
    }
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
    let mut dotted = MetronomeMark::default().with_referent(Duration::new(1.5).unwrap());
    dotted.set_number(Some(72.5));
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
    let mut line = Stream::default();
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
    let mut line = Stream::default();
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
    for (tonic, mode, expected) in [
        ("Bb", "major", r"\key bes \major"),
        ("F#", "minor", r"\key fis \minor"),
        ("D", "dorian", r"\key d \dorian"),
    ] {
        let key = Key::from_tonic_mode(tonic, mode).unwrap();
        assert_eq!(key_scheme(&key).trim(), expected);
    }
}

#[test]
fn closing_a_measure_emits_its_explicit_barline_only_once() {
    for (kind, sign) in [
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
    assert_eq!(converter.lyric_text(Some(&end)), r#""sic"__"#);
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
    converter.append_owned(symbol.into()).unwrap();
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
        converter.append_owned(symbol.into()).unwrap();
        assert_eq!(
            converter.tree.str_of(converter.top).trim(),
            format!(r#"<>^\markup "{expected}""#)
        );
    }
}
