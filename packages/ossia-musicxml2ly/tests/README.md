# MusicXML → LilyPond import tests

## Unit tests

Run the in-memory tests from the repository root without LilyPond or the
external corpus.

```sh
cargo test --locked -p ossia-musicxml2ly --lib
```

The test files mirror `src/`. To focus on one module, append a filter such as
`musicxml::read::tests` for measure parsing or `lily::tests` for LilyPond output.

## Unpitched instruments

Upstream `musicxml2ly` uses display positions for unpitched notes
and loses their playback keys. The [drum kit patch](../../../vendor/patches/)
resolves instrument references before writing LilyPond. A staff position
alone cannot distinguish sounds that share it. On upgrade, run the tests
below without the patch first. Remove it when the upstream converter preserves
the sounds and timing and reports ambiguous mappings.

Both routes read the drum spellings and MIDI keys from `ossia_types::DrumSound`.
The last hunk of the LilyPond patch bundles that catalog for offline installation.
After changing the shared aliases, regenerate the hunk from the repository root.

```sh
OSSIA_UPDATE_UNPITCHED=1 cargo test --locked -p ossia-engine --lib musicxml2ly_catalog_matches_shared_sounds
shasum -a 256 vendor/patches/lilypond-*-drum-kit.patch
```

Update the patch SHA-256, recipe revision and target build IDs in
`vendor/ENGINE.lock` when the patch changes. Run `pnpm engine:install` and
`pnpm engine:verify`, then set `OSSIA_TEST_LILYPOND_ROOT` to the installed
engine directory and run the import tests.

```sh
cargo test --locked -p ossia-engine --lib musicxml_direct::drum_import -- --include-ignored
```

The regular test checks the generated catalog and lock checksum. The native
tests also convert every alias through both routes and compare rendered MIDI
keys, channels and onsets for the mixed score and MIDI writer fixtures.

## Corpus regression

[LilyPond's MusicXML suite][lilypond-tests] was designed for `musicxml2ly`.
This check uses the expanded [W3C Music Notation Community Group corpus][suite],
pinned at `0618bdee1bfcb965ffdd9f4e52271c909d744fd1`. It is an MIT-licensed
fixture collection, not a W3C conformance certification or a reference for
pixel-perfect engraving. The fetch script checks it out into the ignored
`tests/corpus` directory.

The runner compares the standalone Ossia converter and `musicxml2ly` using
the same inputs and the same LilyPond archive from
`vendor/ENGINE.lock`. All **185** inputs (184 MusicXML files and one MXL) run,
including intentionally unusual or malformed fixtures. The MXL container is
unpacked to its root MusicXML to isolate conversion rather than test the
app's MXL package validation. This check does not start the desktop app.
See the [desktop-worker benchmark](../../../benchmarks/cases/musicxml/README.md) for
additional playback and Ossia-specific engraving-event assertions.

### Run locally

Run from the Ossia repository root. Use the installed `bin/lilypond` and
`bin/musicxml2ly` from the full LilyPond archive (not isolated binaries).

```sh
python3 packages/ossia-musicxml2ly/tests/fetch.py
cargo build --locked -p ossia-musicxml2ly
PYTHONDONTWRITEBYTECODE=1 python3 packages/ossia-musicxml2ly/tests/run.py \
  --lilypond-root "$(node scripts/engine/engine.mjs path)" \
  --converter target/debug/ossia-musicxml2ly \
  --output /tmp/ossia-musicxml-results
```

The output directory must not already exist. The runner requires the pinned
Git revision and rejects local changes under `xmlFiles`. Use `--corpus` to
select another checkout. `--report-only` measures without gating.

To compare a candidate with a saved standalone converter, including the
exit status, successful output bytes and failure diagnostics for each input:

```sh
python3 packages/ossia-musicxml2ly/tests/compare.py \
  --reference /path/to/reference-converter \
  --candidate target/debug/ossia-musicxml2ly
# Repeat with --ignore-page-layout to compare that option.
```

### What passes

1. **Conversion:** exit zero and a nonempty LilyPond output file.
2. **Engraving:** LilyPond exits zero and produces nonempty SVG output. Reported
   warning counts distinguish conversion from engraving. Each fixture also has
   a ceiling for internal errors, missing contexts, conflicting events and
   discarded events, even if the process exits successfully. Missing ceilings
   default to zero.
3. **Basic playback fidelity:** 25 selected inputs have an independent
   note-event oracle derived from MusicXML. The test compares MIDI pitch,
   onset and duration against it, tolerating one MIDI tick for rounding. This
   is not a check of all rhythms, repeats, harmony, voice assignment, layout,
   or dynamics; such features have no score here unless separately asserted.
   The oracle handles tied notes and explicit transpositions, including
   octave changes. The percussion example has no MIDI drum mapping, so its
   unpitched attacks use staff positions as surrogate pitches. These checks
   leave drum sound selection unverified.
4. **Alternative endings:** `45b` checks for two numbered volta blocks and
   compares explicitly unfolded MIDI against five expected whole-note attacks.
   The runner also assigns distinct pitches to the four measures and checks
   the unfolded pitch order C–D–C–E–F. This is separate from Ossia's
   ordinary folded-score playback.

The report (`report.json` and per-fixture logs) keeps the stages separate.
The gate compares each named result to `baseline.json` and fails regressions,
rather than comparing totals that could hide a regression behind an unrelated
improvement. For deliberate corpus changes, update the checked-out revision,
the manifest, and the measured baseline together. When a fix lifts an expected
failure, update its baseline entry as part of the fix to prevent backsliding.

### Reference results

| Converter       | Conversion | Engraving | Scoped MIDI |
| --------------- | ---------: | --------: | ----------: |
| `musicxml2ly`   |    185/185 |   185/185 |       25/25 |
| Ossia converter |    185/185 |   185/185 |       25/25 |

The runner also checks free-meter timing, chord names, a fret diagram,
and open repeat barlines. The corpus cross-voice slur case is also checked
against the same score without slurs for MIDI equality. Cross-staff and
cross-voice slurs are checked by the ignored native engine tests with the
locked LilyPond engine, including cross-voice grace-note endpoints, consecutive
grace notes and different voice orders. Additional checks inspect source for
after-graces, dynamics, common ornaments, text, rehearsal marks and figured
bass, check printed lyrics in SVG and verify MIDI during a mid-measure
transposition change under a cross-bar octave line on one staff of a two-staff
part. For `33d`, `33da` and `33db`, the SVG check measures the label, side and
covered noteheads of each bracket. Invalid sizes in `33e` must trigger a
diagnostic and produce no bracket. All four also compare MIDI with and without
the octave directions.

[Hairpin checks](hairpin_cases.py) inspect SVG endpoints, opening direction,
placement and the red line in `34b`. Seven corpus fixtures, a
[cross-bar example](fixtures/cross-bar-hairpins.musicxml) and a
[triplet example](fixtures/tuplet-hairpin.musicxml) are rendered with and
without wedges. The triplet check locates both endpoints halfway through
their notes and tests a second hairpin starting at the barline. MIDI pitch,
onset and duration must stay identical.
Velocity checks cover grace notes, explicit dynamics, stops, restarts and an
unaffected upper staff. Five fixtures (`31a`, `31b`, `31d`, `33a` and `43e`)
also have independent MusicXML timing checks. The independent reader cannot
infer grace timing in `24g` or pitches for the two empty `<unpitched/>`
elements in `34b`.

The [parallel cursor fixture](fixtures/parallel-cursors.musicxml) covers
anonymous forwards, overlapping intervals that reuse a voice ID, and
simultaneous notes with no voice ID. It checks notehead alignment in SVG
and compares all MIDI pitches, onsets and durations with MusicXML through
the next bar.

The [short part fixture](fixtures/short-part.musicxml) uses different
divisions in two parts and two consecutive short bars in the upper part.
It checks the shared downbeats and the final lyric in SVG, and verifies
the pitch, onset and unchanged duration of all eight MIDI notes.

[Note line and lyric checks](note_line_cases.py) verify the last grace note
as the trill endpoint in `33f`, the two symbol-free waves below the staff in
`99c`, and slide styles and labels in `33h`. Seven cases compare MIDI with
and without their lines. Hidden endpoints must produce a diagnostic. The
[cross-staff triplet](fixtures/cross-staff-tuplet.musicxml) checks a single
beam and tuplet, notehead positions on both staves, and playback against the
MusicXML timeline. The lyric checks count syllables and visible extenders in
`61b`, `61f` and `61k`, and verify syllable positions across bars in `61k`.

[Notation and playback checks](semantic_cases.py) verify the six alternate
meter relations in `11i`, the endpoints of the cross-voice, enharmonic and
arpeggio ties and the laissez-vibrer mark in `33k`, and hidden notes in
[`34e`](fixtures/34e-No-Spacing.musicxml). The latter comes from
[LilyPond's MusicXML regression suite](https://gitlab.com/lilypond/lilypond/-/blob/82dc1f58c4f2bebc46ecf61564984ea4fa9f5f5d/input/regression/musicxml/34e-No-Spacing.xml)
under its [MIT license](fixtures/34e-No-Spacing.LICENSE). Variants compare
spacing, mixed-visibility chords and playback with both graphic and sounding
ties. The MIDI checks derive attacks and durations from the input XML.

[lilypond-tests]: https://lilypond.org/doc/v2.27/input/regression/musicxml/collated-files.html
[suite]: https://github.com/w3c-cg/musicxmlTestSuite/tree/0618bdee1bfcb965ffdd9f4e52271c909d744fd1
