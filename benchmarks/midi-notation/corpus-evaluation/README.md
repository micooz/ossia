# MIDI notation corpus evaluation

Evaluate note reconstruction and notation complexity against pinned score MIDI
and visual references. `corpus.json` includes score-generated MIDI, a recorded
piano performance, and manually revised note annotations from a flute
performance. `corpus-transcription.json` adds an exploratory MuScriptor
transcription of the flute recording. Cases are marked as development, holdout,
or previously seen; report each input type separately. Score-generated input and
reference MIDI are usually identical, so these cases test notation and playback
conversion rather than robustness to performance or transcription errors.

## Run

Run commands from the repository root with Python 3, Rust, built UI assets, and a
LilyPond engine. The default engine path is for macOS arm64; on other hosts pass
`--engine`, `--static`, and `--cli` as needed. Use a new output directory and an
available port for each run.

```sh
python3 -m venv /tmp/ossia-midi-eval
/tmp/ossia-midi-eval/bin/pip install -r benchmarks/midi-notation/corpus-evaluation/requirements.txt
cargo build -p ossia-desktop --no-default-features
/tmp/ossia-midi-eval/bin/python benchmarks/midi-notation/corpus-evaluation/fetch.py --manifest benchmarks/midi-notation/corpus-evaluation/corpus.json --data-dir .docs/midi-notation-evaluation/data
/tmp/ossia-midi-eval/bin/python benchmarks/midi-notation/corpus-evaluation/run.py --manifest benchmarks/midi-notation/corpus-evaluation/corpus.json --data-dir .docs/midi-notation-evaluation/data --output-dir .docs/midi-notation-evaluation/run-1 --beat-model-dir /path/to/beat-this-revision --port 18644
```

Beat This! cases require an installed model; without it, omit the model argument
and the affected cases will report failures. The runner uses an isolated temporary
home and a copy of the CLI; it does not modify the user's library. Each case
produces PDF, LilyPond, and playback MIDI files. `results.json` records SHA-256
hashes for the input manifest, metrics, CLI, engine resource manifest, and model
files. `fetch.py` verifies each file against its manifest hash. The violin source
MIDI lacks an instrument program, so the input adds violin program 40 while
retaining the original. The violin and flute MIDI files cover the first movement;
the PDFs include subsequent movements.

The transcription cases use a separate manifest. Preparing them for the first
time requires the model and CLI:

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/midi-notation/corpus-evaluation/fetch.py --manifest benchmarks/midi-notation/corpus-evaluation/corpus-transcription.json --data-dir .docs/midi-notation-evaluation/data --cli target/debug/ossia-desktop --muscriptor-dir /path/to/muscriptor-model
/tmp/ossia-midi-eval/bin/python benchmarks/midi-notation/corpus-evaluation/run.py --manifest benchmarks/midi-notation/corpus-evaluation/corpus-transcription.json --data-dir .docs/midi-notation-evaluation/data --output-dir .docs/midi-notation-evaluation/model-run-1 --beat-model-dir /path/to/beat-this-revision --port 18645
```

Model files and generated MIDI are checked against the manifest. Report a hash
mismatch caused by a different inference environment instead of silently
changing the benchmark. The transcribed MIDI is imported as MIDI, so Beat This!
uses synthesized piano audio rather than the original recording. This is not an
end-to-end audio-to-score measurement. MuScriptor uses GM program 72 for its
flutes family; this does not establish that the source is a piccolo.

Rescore both runs with the same metrics before comparing different versions:

```sh
/tmp/ossia-midi-eval/bin/python benchmarks/midi-notation/corpus-evaluation/rescore.py --manifest /path/to/old-manifest.json --data-dir .docs/midi-notation-evaluation/data --run-dir /path/to/old-run --output /path/to/old-scored.json
/tmp/ossia-midi-eval/bin/python benchmarks/midi-notation/corpus-evaluation/compare.py --before /path/to/old-scored.json --after /path/to/new-scored.json --before-manifest /path/to/old-manifest.json --after-manifest /path/to/new-manifest.json --output /path/to/comparison.json
```

The comparison checks metric implementation hashes, input and reference hashes,
import options, and Beat This! model hashes. Cases with mismatched inputs or
settings are not treated as comparable.

## Measurements and interpretation

Time is measured in reference quarter notes. The reference MIDI and the generated
score's playback MIDI are matched one-to-one by pitch and onset, with precision,
recall, and F1 reported. The joint metric also compares durations. The onset
tolerance is 1/8 quarter for the broad metric and 1/32 quarter for the strict
metric. Duration tolerance is the larger of the onset tolerance and 20% of the
reference duration. Pitch multiset F1 ignores timing; input pitch retention
compares pitch counts before and after import. Neither proves note ordering.
Zero-duration events are counted and excluded rather than treated as verified.

Raw scores do not shift or scale time. Separate diagnostics align first onsets
and apply 1/2 or 2 times the pulse level; these can reveal start or beat-level
ambiguity but do not replace the raw scores. Performances and annotations may
differ from an edition, and reference MIDI repeats, ornaments, and durations
may differ from the written score. A high broad onset score does not guarantee
correct rhythm. Reproducing small performance timing deviations is not itself
the goal of notation.

Readability measures are proxies: the share of playback notes shorter than a
thirty-second note, the share of onsets off sixteenth and triplet grids, and,
when source analysis is complete, written noteheads per playback attack. For a
single treble-clef guitar part, estimated average ledger lines and the share of
notes with at least three ledger lines depend on approximate enharmonic spelling.
These are not visual quality scores. Tuplets, ornaments, ties, and multiple
voices may be appropriate; compare representative PDF passages manually and
record the scope of review. Consider pitch, key, meter, voices, rests, and
rhythmic readability together.

Original source material is not included. See the manifests for sources,
licenses, derivations, and hashes. Some sources restrict commercial use or have
mirror terms that require verification. Check score correspondence, repeats,
and movement boundaries for each case.

```sh
/tmp/ossia-midi-eval/bin/python -m unittest discover -s benchmarks/midi-notation/corpus-evaluation -v
```
