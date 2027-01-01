# Verification

## Local data retention

Store research, development experiments, performance checks and verification
in `.docs/YYYY-MM-DD/<task>/`. Reserve `.bench/` for the
[benchmark suite](../benchmarks/README.md). Dated suite runs follow the same
retention rules. Shared verification and packaging caches in `.docs/.cache/`
are outside dated cleanup. Use the local start date. Keep the
conclusions, reproduction steps and essential evidence together so that
the report remains useful after temporary files expire.

| Location                                     | Retention |
| -------------------------------------------- | --------- |
| Task `tmp/` for disposable builds and caches | 3 days    |
| Task `artifacts/` for reproducible outputs   | 7 days    |
| Whole task                                   | 14 days   |
| Standalone `.docs/YYYY-MM-DD/*.md` notes     | 30 days   |

Count local calendar days from the later of the date folder and the latest
content modification among its unprotected files. Mark ongoing tasks with
`.active` until completion. Use `.keep` with a reason for long-term material.

- A marker at the task root protects the whole task. A nested marker, `.git`
  or `.lock` protects only its containing directory and descendants.
- Keep an Ossia home containing `library.sqlite` intact. Other database files,
  SQLite sidecars and likely backups are protected individually.
- Preserve symbolic links and their direct destinations in the local data
  trees. The cleaner reads link names without walking through links.
- Expired siblings remain eligible. A protected item inside `tmp/` or
  `artifacts/` does not extend the lifetime of unrelated outputs.

Run `pnpm clean:local` to preview logical sizes and paths. Use `--json` for
the skipped list, `--scope docs` or `--scope bench` to narrow the scan and
`--days N` to override the whole-task lifetime only. Check for ongoing work,
unique inputs and links from retained notes. Pin any exceptions and repeat
the preview. Run the same command with `--apply` to rescan and permanently
remove eligible entries and empty date folders. Cleanup is manual.

## Verification suites

Run the source analysis, Jianpu, playback, audition and selection suites without a library or server.

```sh
pnpm verify
```

The combined command generates one render bundle per score source. Playback,
audition and selection checks share its SVG, MIDI and geometry data.

Pass case IDs to run all three checks for those scores:

```sh
pnpm verify bach-goldberg-aria
```

Run a suite on all cases or select case IDs:

```sh
pnpm verify:playback
pnpm verify:playback xinhu-ledger bittersweet-ties
pnpm verify:audition
pnpm verify:audition sor-original-locations
pnpm verify:selection
pnpm verify:selection doraemon-original bach-sheep-four-hands sor-original-locations
pnpm verify:source
pnpm verify:source duet-grace-tuplets
```

## MusicXML import and export

Run `cargo test -p ossia-ly2xml` for in-memory export tests.
Run `pnpm verify:musicxml` with the installed LilyPond engine. CI runs this
suite on Linux. The import regression checks that a mid-measure clef stays on
the correct staff and beat, with the tied note still playing as one attack.
The [expression regressions](../packages/ossia-engine/tests/native_musicxml/expressions.rs)
check the extracted marks and their note anchors, including fingerings on
individual chord heads, glissandi, octave shifts, pedals, after-graces and
nested tuplets. For a new notation feature, assert the expected XML and
verify unaffected pitches, durations and measure cursors. For lossy
conversion, check the diagnostic as well as the remaining notation.

### Official LilyPond export cases

Run the [selected regression cases](../packages/ossia-engine/tests/lilypond_regression.rs)
with the installed engine. The optional filter matches Rust test names.

```sh
pnpm verify:musicxml --official
pnpm verify:musicxml --official trill_spanner
pnpm verify:musicxml --official catalog::tuplet
pnpm verify:musicxml --official unsupported::
```

The first run uses `curl` to cache the [LilyPond 2.26.0 regression archive](https://gitlab.com/lilypond/lilypond/-/tree/v2.26.0/input/regression)
under `.docs/.cache/lilypond-regression/`. Each run verifies its SHA-256 and uses
`tar` to unpack fresh inputs. The default native suite runs offline without
this archive. Set `OSSIA_TEST_MUSICXML_XSD` to enable schema checks in either suite.

Select self-contained scores from `input/regression` and review embedded
Scheme. Replace hyphens in the upstream filename with underscores for the
Rust test name. Keep files needing external includes, expected compiler
failures and tests without musical content out of this suite.

- Use a focused case for musical expectations such as the note carrying a
  tie, the order of repeat boundaries or the displayed and sounding tempos.
- The [catalog](../packages/ossia-engine/tests/lilypond_regression/catalog.rs)
  checks part, measure and note counts, required XML elements, measure timing
  and expected warnings. A note count includes rests, grace notes and every
  chord head. Layout specimens can exercise the same musical structures.
  Review any changed counts against the source before updating them.
- [Unsupported features](../packages/ossia-engine/tests/lilypond_regression/unsupported.rs)
  must return the intended feature error. Move a case to the export tests
  when support lands. Report these rejections separately from successful
  exports. A passing suite establishes only the assertions it exercises.

### MusicXML import corpus

For the standalone converter, use the [MusicXML converter regression
harness](../packages/ossia-musicxml2ly/tests/README.md). It runs the complete pinned
community corpus against both converters with the same LilyPond release.
Per-fixture conversion, SVG rendering and selected MIDI assertions are
separate results; rendering success is not a fidelity score.

### Cross-staff and cross-voice slurs

To check cross-staff and cross-voice slurs, including MIDI and note mapping,
set `OSSIA_TEST_LILYPOND_ROOT` to the installed LilyPond directory printed by `node scripts/engine/engine.mjs path` and
run:

```sh
cargo test -p ossia-engine --test native_engine slurs_preserve_playback_and_location -- --ignored
```

Set `OSSIA_TEST_MUSICXML_XSD` to a local MusicXML 4.0 schema with its imports
resolved locally to enable offline schema validation with `xmllint`.

## Instruments and drum kits

Run `pnpm build:backend` and set `OSSIA_TEST_LILYPOND_ROOT` to the installed
LilyPond directory printed by `node scripts/engine/engine.mjs path` and `OSSIA_TEST_EXECUTABLE` to the absolute path of
the debug desktop binary. Use the same patched engine as the app.

```sh
cargo test -p ossia-types --test contracts
cargo test -p ossia-midi2xml -p ossia-score --tests
cargo test -p ossia-engine --lib native_gm_ensemble -- --ignored
cargo test -p ossia-ly2xml
pnpm verify:musicxml
cargo test -p ossia-engine --test native_drums -- --ignored
cargo test -p ossia-engine -p ossia-backend --lib drum -- --ignored --test-threads=1
cargo test -p ossia-backend --test native_runtime midi_import_exports_score_and_preserves_playback_events -- --ignored
pnpm test:ui drums.browser.spec.ts
pnpm test:ui:native --grep 'drum kit'
```

The tests check every kit spelling, head selection, a piano playing the kick's
MIDI key at the same time, the starter and skill examples, both MusicXML
converters, and MIDI imports with `all`, `drums` and structured part filters.
Check that a bass and a saxophone keep separate programs even when both
use piano samples. The unpitched writer tests use an anvil with and without
a MIDI mapping. The browser checks cover velocity layers, sample rotation,
choke groups, navigation and playback.

To check transcription separately, export MIDI and WAV from the same score.
For [Rock Groove No. 13](../packages/ossia-backend/resources/starter/drums-rock-13.ly),
use `audioOptions.instruments` set to `["drums"]` if supported. For a mix use
the complete known instrumentation or omit that option. Try both part
selections on the same input. Compare the report's intermediate MIDI to
the original using [drum onset metrics](../benchmarks/pipeline/README.md#drum-kits).
Check the quantized score separately for meter, fills and retained ensemble
parts. Synthetic audio alone cannot establish accuracy on live recordings.

## Jianpu

Run the fixed cases with the installed LilyPond engine. The suite checks PDF and
SVG rendering, MIDI equality with the original, measure selection, playhead
coverage, individual-note audition, and overlapping rhythmic symbols.
Cases with `compareOriginal` also compare browser playback and the engraved staff
assignment of each note and rest. Pass `--compare-original` to enable these
checks during an audit.

```sh
pnpm verify:jianpu
pnpm verify:jianpu piano-prelude pickup
pnpm audit:jianpu
pnpm audit:jianpu DOCUMENT_ID
pnpm audit:jianpu /absolute/path/to/score.ly
```

`audit:jianpu` reads the development library's current `score.ly` files, or the
specified documents and files. It renders a temporary copy and reports each
case as JSON, with source line and column when available. In audit mode, any
unsupported input or failed check produces a nonzero exit status. Use
`--base=` to select another HTTP endpoint for the same development library.

Add reproducible cases to `tests/fixtures/jianpu/cases.json`. For supported scores,
record independently verified measure and staff counts. For intentionally
unsupported notation, record the expected diagnostic and source line when known.
An expected rejection must fail both visual formats and produce no visual pages.

Run `pnpm build:backend` and `pnpm test:ui:native --grep Jianpu` to check measure
selection and cross-page playback in the browser.

## Score excerpts

Run `pnpm verify:crop` to render and crop fixed examples covering numbered
notation, staff notation, guitar tablature and passages across systems. The
checks compare the exported SVG clipping regions
with engraved noteheads, chord names and headings in the original pages, and
check crop bounds and output structure. Inspect the images when changing crop
logic: these checks share Ossia's measure mapping, do not establish that every
notation mark is intact, and do not compare the PNG pixels. The suite also runs
as part of `pnpm verify`.
Cases are defined in `tests/fixtures/crop/cases.json`; the Rust fixture renderer
exports the images and geometry, while `scripts/verify/crop-audit.mjs` performs
the checks. Pass case IDs to `pnpm verify:crop` to run individual cases.

## Playback fixtures

Each case in `tests/fixtures/playback/cases.json` references a LilyPond source
derived from a reported issue. Prefer a complete score with personal metadata
removed, and verify that redaction preserves the relevant behavior. Use small
independent excerpts for distinct musical rules or isolated diagnosis. A passing
case requires the full-score structural audit and its declared checkpoints to
pass. The command builds the current engine, renders each source with the
installed LilyPond, and audits sounding-note coverage, notehead associations,
timed groups and playhead movement across every page. Any finding fails the
suite, including cases with an empty `checks` array. Manual checkpoints add
independent pitch, timing and source-position expectations; they must not be
copied from current output.
CI installs the locked Linux LilyPond engine for the score fixtures. Local and
CI audition browser tests run the same selected regression ranges.

To add a case, add a self-contained `.ly` source and an entry in `cases.json`.
Confirm the case fails for the reported problem before applying its fix; retain
the original score where necessary to reproduce the issue.
For `mapped` or `playhead` checks, specify `time` in seconds, MIDI `pitch`, and
a source `needle` that occurs exactly once. `offset` is the character offset
within that needle. Optional `continuation` and `continuationOffset` require
both ends of a tie to be in the same group; `duration` checks the sounding
duration. A `rest` check specifies `time`, `duration`, `needle` and `offset` for
a silent rest. A `forward` check verifies that positions exist and do not move
backwards within a time range. Use `playhead` only when the chosen notehead is
expected to intersect the line at that time; simultaneous voices may choose
another valid notehead. Keep browser tests for interactions, scheduling, and
DOM rendering that the fixture runner does not exercise.

## Individual audition

`pnpm verify:audition` renders every case in `cases.json`.
Explicit case IDs select a subset. Complete scores cover the local library's
piano, guitar, ukulele, violin and ensemble examples; focused excerpts retain
checks for individual musical constructs. It checks every visible notehead for a
clickable hit region, one timed single-pitch group, a matching sounding attack
and reachability through the page's ordinary arrow-key navigation. Tied
continuations may share their attack's group. Timed groups with no pitches are
intentionally silent notation, such as dead notes; they must remain clickable
and keyboard-reachable, and are counted separately. Coincident unisons are counted
separately when they occupy identical bounds and produce the same pitch and
onset. Every sounding onset also compares the combined audition's pitches and
counts with the MIDI attacks, including independent unison performers.

The command also runs Chrome against the generated SVG, geometry and playback
data. It clicks the noteheads in selected ranges, walks each voice forwards and
backwards through notes and rests, checks selection highlighting, and compares
Alt/Option-click against simultaneous MIDI attacks. It records calls to the
real audio player while allowing playback to run, including duplicate-attack detection across notation
and TAB. This checks scheduled pitches, not the sound heard through speakers.
A separate browser test advances a controlled audio clock through every group
onset in those ranges and checks the displayed playhead against the audited trace.
Sound output is stubbed for this positioning test. Independent
fixture checkpoints and the structural audit validate the trace itself.
Browser cases run in parallel after all data audits pass.
Install Chrome with `pnpm --filter @ossia/desktop exec playwright install chrome`.

Local and CI runs use `tests/fixtures/playback/audition-ranges.json`. The ranges
cover historical failures and distinct score features, including ties,
tablature, long rests, cross-staff voices, page transitions and ornaments.
Set `OSSIA_AUDITION_SUITE=full` to exercise every page and onset in the browser
for the retained fixtures.

To audit the current library without changing scores:

```sh
pnpm audit:audition
pnpm audit:audition -- <document-id>
pnpm audit:audition -- --base=http://127.0.0.1:3211/api/v1/
pnpm audit:audition -- --input=path/to/playback-fixture.json
```

The JSON report includes every failed notehead's page, source location and
reason. Any finding or failed request makes the command fail. This data audit
uses the page's hit testing and navigation helpers; it does not run a browser.
Rebuild and restart the backend after Rust changes. Engraved event metadata
requires a render from the current engine.

## Measure selection

The selection suite renders the same fixtures and visits staff whitespace
between engraved barlines on every page. It tests the browser's hit function,
then checks that each selected measure resolves to source spans covering its
engraved notes and rests. Declared measure counts and staff counts also check
engraved order, including pickups and alternate endings. The report counts one
cell for each staff and engraved measure interval.

Both selection commands fail on any finding. `pnpm verify:selection` uses the
committed fixtures. `pnpm audit:selection` reads the active documents from the
development backend's project library at `.ossia` and renders each local source
in a temporary directory. Pass document IDs to audit those files directly.

```sh
pnpm audit:selection
pnpm audit:selection <document-id> [<document-id> ...]
```

## Playback audit

Start the development backend from the current checkout, then run:

```sh
pnpm audit:playback > .ossia/playback-audit-report.json
pnpm audit:playback -- <document-id>
pnpm audit:playback -- --base=http://127.0.0.1:3211/api/v1/
pnpm audit:playback -- --expect=path/to/checked-onsets.json
```

The command reads the current render of each score through the local HTTP API;
it does not modify scores. The backend must be rebuilt and restarted after Rust
changes. The JSON report records the title, onset coverage, source locations,
coordinates and times. Any finding, untimed group, failed request or
incompatible snapshot makes the command fail.
`trace` records the selected position at each group onset and the held position
when locating fails. Compare it with independently checked score examples when
validating a mapping change.

For independently checked examples, `--expect` accepts a JSON object keyed by
document ID. Each value has the exact `sourceHash` and a `checkpoints` array of
`{ "time": 0, "page": 1, "system": 0, "sourceByteStart": 123 }` objects.
Times are seconds; source offsets are zero-based UTF-8 bytes. The expected
source offset must belong to the selected note at that onset. A stale source or
an omitted expected document is an error; a mismatch is an issue. Expectations
must be established from independent evidence, not copied from the audit trace.

- `unlocated`: the same locator used by the page cannot find one unambiguous
  position for the chosen group; playback holds the previous position.
- `backward`: the chosen position moved backwards in score order. A repeat,
  alternate ending, grace note or polyphony may make this legitimate; inspect
  the score and timing before calling it a bug.
- `unmapped-note`: a sounding note has no group with the same pitch and onset.
- `unmapped-head`: a visible notehead belongs to no playback group. Silent
  notation, ornaments and unsupported notation need individual review.
- `out-of-range-group`: a timed group starts at the playback endpoint or extends
  beyond it, including a trailing rest omitted from the total duration.
- `multiple-positions`: one group contains noteheads at different positions.
  Ties and displaced chord noteheads commonly do this correctly; inspect the
  source and the note-to-time correspondence before treating it as an error.

These are diagnostic checks, not a musical oracle. A pitch/onset match does not
prove that a note was matched to the correct occurrence, nor that MIDI matches
the intended score. Simultaneous voices need not all move the playhead. The
audit does not exercise the browser, audio output, seeking, repeats or the
visible animation in real time. Verify confirmed failures with independent
score or MIDI evidence and add a focused regression test before fixing them.

## Native integration tests

CI runs MusicXML export checks and the full engine, selection, playback
ornament, drum and library integration targets with the locked LilyPond
distribution. The Linux runner installs Noto CJK and DejaVu fonts for PDF
export. Run the five integration targets locally from the repository root
with the engine installed.

```sh
export OSSIA_TEST_LILYPOND_ROOT="$(node scripts/engine/engine.mjs path)"
export OSSIA_TEST_LY_INPUTS="$PWD/tests/fixtures/inputs/inline-staff.ly"
cargo test --no-fail-fast -p ossia-engine -p ossia-library \
  --test native_engine --test native_selection --test native_playback_ornaments \
  --test native_drums --test native_library -- --include-ignored --test-threads=2
```

The `@ci-native` browser tests exercise the real backend, Jianpu playback,
score editing, drawing, history and exports.

The native browser tests use the installed engine for the current platform and
the built backend by default. `OSSIA_TEST_LILYPOND_ROOT` and
`OSSIA_TEST_EXECUTABLE` select other builds; `OSSIA_TEST_SELECTION_SOURCE` can
replace the included score for the audition test.

Other ignored Rust tests cover backend CLI/MCP lifecycle and installed Agent hosts.
Their prerequisites are stated on each test; run selected targets with
`cargo test -p <crate> --test <target> -- --ignored` after setting the required
paths. External-score and host tests also require the corresponding input or
installed application. Ignored subprocess fixtures are invoked by their
parent tests and are not standalone checks.

macOS app-bundle and OS-specific path and command tests live in `macos.rs`,
`*_windows.rs` and `*_unix.rs` alongside their owning modules. Windows registry integration
tests live in `tests/scripts/platform/windows/`;
the registry cleanup logic is tested independently of the OS. Browser
modifier-key tests live in `packages/desktop/tests/score/annotation-platform.browser.spec.ts`
and run on each supported CI platform.

CI runs portable script tests and Unix-specific tests on Linux, and
Windows-specific tests on Windows. Put native script tests under
`tests/scripts/platform/unix/` or `tests/scripts/platform/windows/`.

## Open in Ossia

Use an isolated library and a self-contained test score cleared for source
distribution. Follow [the publisher instructions](publishing-website-scores.md#publish-editable-source).
The native tests use `tests/fixtures/contracts/website-import.json` for direct
opens with a static v2 package and `tests/fixtures/contracts/website-score.json` for the legacy offline payload.
Both compile the same two-bar score and reopen a temporary library. The
offline case reads the local file without a website lookup. The desktop tests
wrap the offline payload in gzip and check that raw JSON is rejected.

```sh
pnpm test:website
cargo test -p ossia-desktop website
OSSIA_TEST_LILYPOND_ROOT=/path/to/locked/distribution cargo test -p ossia-backend --lib -- website offline score_copy score_drop --include-ignored
```

Before release, test the installed macOS and Windows builds with a reviewed
publication on the official origin. Check cold start and an already running
app, then block loopback access and open the downloaded package. Verify that
opening the same package twice selects one copy. Restore loopback access,
open the same score from the website and verify that the local copy retains
its settings. Edit its source and open the website score and file again. Check that the original and edited workspaces both exist.
Export a draft with invalid syntax, then import it in another library and
correct it. Check that history stops at the chosen version and that each
revision retains its own annotations and drawing after reopening the library.
Move that copy to the trash, disconnect from the network, cancel the file trust prompt, then reopen the file and confirm. Verify that both copies remain
recoverable. Try an older installation and a machine without Ossia. Both
should offer installation or update without a minimum version number.
