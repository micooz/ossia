use crate::{
    CompileOptions, DocumentId, Engine, InputFormat, RenderFormat, RunContext, SourceSnapshot,
};
use ossia_midi2xml::{
    write_musicxml_parts, NotationInstrument, NotationPart, QuantizedNote, TimeSignature,
};
use ossia_score::{parse_midi, MidiDivision};
use std::{fs, path::PathBuf, time::Duration};

fn quantized(pitch: u8, start_tick: u64, end_tick: u64) -> QuantizedNote {
    QuantizedNote {
        pitch,
        velocity: 90,
        start_tick,
        end_tick,
        piano_staff: None,
        staccato: false,
    }
}

// Exercise the actual MIDI notation writer, including instrument ID renumbering
// when the kit follows a pitched part. The two instruments share a MIDI key.
fn performance_xml() -> String {
    let melody = [quantized(42, 0, 1920)];
    let drums = [
        quantized(36, 0, 480),
        quantized(42, 0, 480),
        quantized(38, 480, 960),
        quantized(46, 480, 960),
        quantized(36, 960, 1440),
        quantized(49, 1440, 1920),
    ];
    write_musicxml_parts(
        &[
            NotationPart {
                instrument: NotationInstrument::Cello,
                notes: &melody,
                staves: None,
            },
            NotationPart {
                instrument: NotationInstrument::Drums,
                notes: &drums,
                staves: None,
            },
        ],
        &[TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4,
        }],
        0,
        None,
        &[],
    )
    .unwrap()
}

#[test]
fn performance_kit_is_playable_in_the_rust_importer() {
    let ly = ossia_musicxml2ly::convert(&performance_xml(), Default::default()).unwrap();
    for token in [r"\new DrumStaff", r"\drummode", "bd", "sn", "hho", "cymc"] {
        assert!(ly.contains(token), "{ly}");
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn both_routes_preserve_kit_channels_keys_and_onsets() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::new(Duration::from_secs(180));
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let fixture = include_str!("../../../ossia-musicxml2ly/tests/fixtures/drum-kit.musicxml");
    for (case, xml, expected) in [
        (
            "fixture",
            fixture,
            vec![
                (0, false, 62),
                (0, true, 36),
                (0, true, 42),
                (1, true, 38),
                (1, true, 42),
                (2, true, 36),
            ],
        ),
        (
            "midi",
            &performance_xml(),
            vec![
                (0, false, 42),
                (0, true, 36),
                (0, true, 42),
                (1, true, 38),
                (1, true, 46),
                (2, true, 36),
                (3, true, 49),
            ],
        ),
    ] {
        let report = engine
            .convert(xml.as_bytes(), InputFormat::MusicXml, None, &run)
            .unwrap();
        assert!(report.blocking.is_empty(), "{report:?}");
        let official = report.source.unwrap();
        let rust = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
        for (route, source) in [("official", official), ("rust", rust)] {
            assert!(
                source.contains(r"\drummode") && source.contains(r"\new DrumStaff"),
                "{source}"
            );
            let assets = work.path().join(format!("{case}-{route}"));
            let snapshot =
                SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
            let render = engine
                .compile(
                    &snapshot,
                    &CompileOptions {
                        formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                        point_and_click: true,
                    },
                    &assets,
                    &run,
                )
                .unwrap();
            assert!(render.format_errors.is_empty(), "{source}\n{render:?}");
            assert!(!render.pages.is_empty());
            let midi =
                parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap()).unwrap();
            let MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
                panic!()
            };
            let mut actual: Vec<_> = midi
                .tracks
                .iter()
                .flat_map(|t| &t.notes)
                .map(|n| (n.time, n.channel == 9, n.note))
                .collect();
            actual.sort_unstable();
            let expected: Vec<_> = expected
                .iter()
                .map(|&(beat, kit, key)| (beat * u64::from(ticks_per_quarter), kit, key))
                .collect();
            assert_eq!(actual, expected, "{route} {case}\n{source}");
        }
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn both_routes_match_the_shared_kit_and_report_unresolved_parts() {
    use crate::DrumSound;
    use std::fmt::Write;

    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::new(Duration::from_secs(180));
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let mut instruments = String::new();
    let mut assignments = String::new();
    let mut measures = String::new();
    // Exercise the name-only path as well as key selection for shared keys.
    let mut expected = Vec::new();
    for &drum in DrumSound::ALL {
        for (name, with_key) in
            std::iter::once((drum.name(), true)).chain(drum.aliases().map(|alias| (alias, false)))
        {
            let i = expected.len();
            expected.push(drum);
            write!(instruments, r#"<score-instrument id="I{i}"><instrument-name>{name}</instrument-name></score-instrument>"#).unwrap();
            if with_key {
                write!(assignments, r#"<midi-instrument id="I{i}"><midi-channel>10</midi-channel><midi-unpitched>{}</midi-unpitched></midi-instrument>"#, drum.midi()+1).unwrap();
            }
            write!(measures, r#"<measure number="{}">"#, i + 1).unwrap();
            if i == 0 {
                measures.push_str("<attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>percussion</sign></clef></attributes>");
            }
            write!(measures, r#"<note><unpitched/><duration>4</duration><instrument id="I{i}"/><type>whole</type></note></measure>"#).unwrap();
        }
    }
    let xml = format!(
        r#"<score-partwise><part-list><score-part id="Kit"><part-name>Drums</part-name>{instruments}{assignments}</score-part></part-list><part id="Kit">{measures}</part></score-partwise>"#
    );
    let official = engine
        .convert(xml.as_bytes(), InputFormat::MusicXml, None, &run)
        .unwrap();
    let rust = ossia_musicxml2ly::convert(&xml, Default::default()).unwrap();
    for source in [official.source.unwrap(), rust] {
        let actual: Vec<_> = source
            .split_whitespace()
            .filter_map(|word| word.strip_suffix('1'))
            .filter_map(DrumSound::from_lily)
            .collect();
        assert_eq!(actual, expected, "{source}");
    }
    let unresolved = xml.replace(r#"<instrument id="I0"/>"#, r#"<instrument id="missing"/>"#);
    let official = engine
        .convert(unresolved.as_bytes(), InputFormat::MusicXml, None, &run)
        .unwrap();
    let rust =
        ossia_musicxml2ly::convert_with_diagnostics(&unresolved, Default::default()).unwrap();
    assert!(!official.source.unwrap().contains("DrumStaff"));
    assert!(official.losses.iter().any(|s| s.contains("unpitched")));
    assert!(!rust.source.contains("DrumStaff"));
    assert!(rust.diagnostics.iter().any(|d| d.feature == "unpitched"));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn both_routes_require_unambiguous_unpitched_instruments() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::new(Duration::from_secs(180));
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let duplicate =
        r#"<score-instrument id="I"><instrument-name>Kick</instrument-name></score-instrument>"#;
    let triangle =
        r#"<midi-instrument id="I"><midi-unpitched>82</midi-unpitched></midi-instrument>"#;
    let custom = r#"<midi-instrument id="I"><midi-channel>3</midi-channel><midi-unpitched>39</midi-unpitched></midi-instrument>"#;
    let single = "<staff-details><staff-lines>1</staff-lines></staff-details>";
    for (name, sound, extra, staff, expected) in [
        ("Anvil", "", custom, "", None),
        ("Snare", "", duplicate, "", None),
        ("Snare", "", triangle, "", None),
        ("Snare", "", "", single, None),
        ("Triangle", "metal.triangle", triangle, "", None),
        ("Other", "strings.snare", "", "", None),
        ("军鼓", "", "", "", Some("sn")),
        ("强音镲 1", "", "", "", Some("cymc")),
        ("Kick_Drum", "", "", "", Some("bd")),
        ("Other", "drum.snare", "", "", Some("sn")),
        ("ridecymbalb", "", "", "", Some("cymrb")),
    ] {
        let xml = format!(
            r#"<score-partwise><part-list><score-part id="P"><part-name>Percussion</part-name>
            <score-instrument id="I"><instrument-name>{name}</instrument-name>
            <instrument-sound>{sound}</instrument-sound></score-instrument>{extra}
            </score-part></part-list><part id="P"><measure number="1">
            <attributes><divisions>1</divisions><clef><sign>percussion</sign></clef>{staff}</attributes>
            <note><unpitched><display-step>F</display-step><display-octave>5</display-octave></unpitched>
            <duration>4</duration><instrument id="I"/><type>whole</type><notehead>diamond</notehead></note>
            </measure></part></score-partwise>"#
        );
        let official = engine
            .convert(xml.as_bytes(), InputFormat::MusicXml, None, &run)
            .unwrap();
        assert!(official.blocking.is_empty(), "{official:?}");
        let rust = ossia_musicxml2ly::convert_with_diagnostics(&xml, Default::default()).unwrap();
        for (source, warned) in [
            (
                official.source.unwrap(),
                official.losses.iter().any(|s| s.contains("unpitched")),
            ),
            (
                rust.source,
                rust.diagnostics.iter().any(|d| d.feature == "unpitched"),
            ),
        ] {
            assert_eq!(warned, expected.is_none(), "{xml}\n{source}");
            assert_eq!(source.contains("DrumStaff"), expected.is_some(), "{source}");
            if let Some(token) = expected {
                assert!(source.contains(&format!("{token}1")), "{source}");
            } else {
                assert!(
                    source.contains("harmonic-mixed") && source.contains("f''"),
                    "{source}"
                );
            }
        }
    }
}

// Keep installation independent of Cargo. The final file in the vendor patch
// is generated here, then pinned by the same checksum as the converter code.
#[test]
fn musicxml2ly_catalog_matches_shared_sounds() {
    use ossia_types::DrumSound;
    use std::{collections::BTreeSet, fmt::Write};

    let vendor = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor");
    let version = ossia_convert_ly::TARGET;
    let file = format!("patches/lilypond-{version}-drum-kit.patch");
    let path = vendor.join(&file);
    let patch = fs::read_to_string(&path).unwrap();
    let header =
        format!("--- /dev/null\n+++ b/share/lilypond/{version}/python/ossia_unpitched.py\n");
    let (prefix, current) = patch
        .split_once(&header)
        .expect("missing generated catalog");
    let mut catalog = format!(
        "+# Generated by musicxml2ly_catalog_matches_shared_sounds. Do not edit.\n+PERCUSSION_CHANNEL = {}\n+SOUNDS = [\n",
        ossia_types::GM_PERCUSSION_CHANNEL + 1
    );
    for &sound in DrumSound::ALL {
        let names: BTreeSet<_> = sound
            .aliases()
            .map(|name| {
                assert_eq!(DrumSound::from_name(name), Some(sound), "{name}");
                name.trim()
                    .to_ascii_lowercase()
                    .replace([' ', '-', '_'], "")
            })
            .collect();
        let row = serde_json::to_string(&(sound.midi(), sound.lily(), names)).unwrap();
        writeln!(catalog, "+    {row},").unwrap();
    }
    catalog.push_str("+]\n");
    let content = format!("@@ -0,0 +1,{} @@\n{catalog}", catalog.lines().count());
    if std::env::var("OSSIA_UPDATE_UNPITCHED").as_deref() == Ok("1") {
        fs::write(path, format!("{prefix}{header}{content}")).unwrap();
    } else {
        assert_eq!(
            current, content,
            "Regenerate the MusicXML catalog as described in the converter tests README"
        );
        let lock: serde_json::Value =
            serde_json::from_slice(&fs::read(vendor.join("ENGINE.lock")).unwrap()).unwrap();
        let entry = lock["patches"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["file"] == file)
            .unwrap();
        assert_eq!(
            entry["sha256"],
            ossia_types::ContentHash::of(patch.as_bytes()).as_str()
        );
    }
}
