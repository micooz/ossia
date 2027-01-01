# Manual piano repair

Use [repair_session.py](repair_session.py) with a [captured desktop run](validation.md)
and its bar report. Keep each cohort in a separate ignored directory under
`.bench/`. Use anonymous operator codes and keep working scores and individual
records private.

## Acceptance criteria

Correct the whole piece against the original reference MusicXML. Preserve
meter, pickup, barlines, pitched attacks, tied durations and independent
voices. Equivalent tie spellings and unfolded repeats are acceptable.
Exclude cosmetic layout, dynamics and ornaments. Edit the supplied `work.ly`
without replacing it with a conversion of the reference. A different reviewer
must compile the result and check every measure.

Use the same time limit, tools and permitted shortcuts within a cohort.
Include reading, listening, compiling and checking in active editing time.
Pause for unrelated interruptions. Count each batch once and each individual
edit by its main purpose. Record abandonment at the time limit. Keep rejected
and unfinished attempts in coverage.

## Recording

Set `CASE` to the assigned manifest ID and `run` to the capture directory.
Use one fresh trial per editor and case.

```sh
tool=benchmarks/cases/midi/repair_session.py
trials=".bench/$(date +%F)/piano-study"
trial=$trials/$CASE-p01
python3 "$tool" start "$trial" --bars "$run/bars.json" \
  --run-dir "$run/desktop/$CASE" --case "$CASE" --editor p01
```

Edit the printed `work.ly` path. Use `pause` and `resume` for breaks.
Record the actual action counts with `finish` or use `abandon` at the time
limit. Run `python3 "$tool" finish --help` for action categories.
The reviewer uses `accept` or `reject` with `--reviewer CODE`.
Keep the finished file unchanged.

```sh
python3 "$tool" summary "$trials" --bars "$run/bars.json" --run-dir "$run/desktop"
```

Time and action medians cover accepted trials only. Read them alongside
coverage and abandonment time. Action counts and review are self-reported.
