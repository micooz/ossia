# MusicXML conversion benchmark

Compare the Ossia worker and LilyPond’s bundled `musicxml2ly` against
the same input. The repository fixtures are small, original examples; an
additional MusicXML corpus can be supplied as positional arguments.

```sh
cargo build -p ossia-desktop --no-default-features
mkdir -p .bench
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin vendor/lilypond/2.26.0-darwin-arm64/bin \
  --output .bench/musicxml-comparison.json \
  --report benchmarks/cases/musicxml/report/converter-fixtures.json --check
```

Use the appropriate bundled LilyPond directory on the host. Add `--check` to
return a nonzero exit code for failed conversion or measured feature checks. The
regular run prints all results even when they reveal a mismatch. The input hashes and
complete converter and probe logs are included in the JSON output. No network,
model, existing data directory or Python package is required.

## Measure timing against an original score

Check the source image and its reference transcription for matching page
boundaries and bar order first. Compare one recognized partwise MusicXML file
at a time and keep the detailed results local.

```sh
out="$(mktemp -d "$PWD/.bench/musicxml-bars.XXXXXXXX")"
python3 benchmarks/cases/musicxml/run.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin vendor/lilypond/2.26.0-darwin-arm64/bin \
  --only-inputs --reference original.musicxml \
  --output "$out/result.json" recognized.musicxml
```

Each converter's `measure_timing` compares three pairs. `recognized` measures
OMR against the reference, `preserved` measures the output against OMR, and
`rendered` measures the output against the reference. The XML reader tracks
the furthest position reached in each part, including forwards and events
before a backup. Output boundaries come from LilyPond's score clock and
measure position. Neither converter supplies the expected bar lengths.

The comparison matches written pitch and local onset (`onset`), then also
requires the written event duration (`duration`). It counts duplicate
noteheads and both ends of ties separately. Times are exact fractions of a
quarter note. It excludes grace notes, rests and silent hidden slur helpers,
and ignores voice and staff assignment. `rendered.absolute` compares pitch
and onset from the start of the score, so one overfull bar can shift every
later onset. This measures notation events before MIDI performance effects.

Inspect `bars` for the signed output minus reference `start_error` and
`length_error`, and each part's `input_lengths`. The `lost` and `gained`
counts track which reference matches disappeared or appeared in conversion.
Bar ordinals include pickups. There is no realignment around missing bars.
Use `--reference-bars N` only for a manually verified common prefix. It is
required for differing XML bar counts. Reference parts must agree on each
evaluated bar length. Use `--allow-shared-unit` to fill missing OMR divisions
only when all declared units agree. Affected parts are listed in
`inferred_divisions_parts` starting at 1.

Incomplete timing comparisons exit with an error. Scores have no acceptance
threshold and leave the existing `--check` criteria unchanged. This mode
cannot be combined with `--report`.

## Focused fixtures

The suite also runs `fixtures/debussy-f10-forward.musicxml` and
`fixtures/debussy-f21-forward.musicxml` separately using `--only-inputs`.
They reduce Copisteria revision `935a273ac188f733af745639a741adaaa180b118`
recognition of low-resolution Debussy manuscript `12148_btv1b100758011`
pages f10 and f21. The original recognized MusicXML SHA-256 values are
`24184ece3dd40ec3aaa71f72bab2f4f79dfc47a31f8057d60cfff34c819c1250`
and `4ebacde06757e4bab6b8bce379b0b2b08518ca3c1c15fef8c5dd652675252260`,
respectively. Each reduced sample retains only a `forward` duration (48 or
84) in a part without a `divisions` declaration. These are regression inputs
from recognition output. Their musical accuracy has not been verified.
Both converters must preserve a positive spacer and a matching score end.
For an isolated forward with declared divisions the benchmark also checks
the exact length. Without divisions, the report leaves the expected length
unset. The Ossia worker's own tests verify its default time unit. Empty
fixtures have no note F1 score or staff mapping for implicit clefs.

Check sustain timing between notes, staccato duration, dynamic velocities and
an unfolded repeat in MIDI:

```sh
python3 benchmarks/cases/musicxml/check_playback.py \
  --desktop target/debug/ossia-desktop \
  --lilypond-bin vendor/lilypond/2.26.0-darwin-arm64/bin
```

The repeat check explicitly unfolds it. Ossia's ordinary MIDI playback plays
the folded score once, as verified by `native_playback_records_folded_volta_repeat_once`.

The script invokes the same worker as the product and the bundled converter
directly, then uses the Ossia LilyPond event probe. It compares note pitch,
onset and duration, ties, clefs, slur endpoints and note grouping within
measures. The input determines which lyrics, repeat, dynamics, pedal and
staccato markers to check. These presence checks do not assess layout,
playback or interactive editing. The XML audit is intended for the
included partwise single-part fixtures and similarly structured piano inputs;
staff and voice identifiers in independent parts may collide. Microtonal pitch,
grace notes, all rest events, and cross-measure voice identity are not audited.
For unsupported probe output the report records a rejection rather than a pass.

The current [recorded comparison](report/converter-fixtures.json) includes per-case
results and provenance. `--report` replaces it atomically after a completed run
and requires `--output` for the complete results and diagnostic logs. It records
the executable, converter, engine, evaluator, fixture and environment hashes;
a dirty workspace and executable hash do not by themselves reconstruct the
source used to build the binary. A failed `--check` is included in the report
and returns a nonzero exit code.
