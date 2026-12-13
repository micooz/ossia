# Manual piano repair study

[repair_session.py](repair_session.py) measures active time spent correcting
the actual desktop LilyPond source. It requires the [bar report](validation.md)
for reference denominators and the corresponding desktop run for the original
output. Sessions are local. Use an ignored directory under .bench, operator
codes without personal information, and only material authorized for the study.
Keep the edited scores and individual records out of Git.

## Task and review

1. Assign cases and anonymous operator codes before seeing scores. Use one
   trial per editor and performance. Counterbalance the order of works and
   takes between editors. Set a common time limit and document tools,
   experience and allowed shortcuts across the cohort. Do not pool assisted
   and unassisted sessions. Keep test runs in a different directory.
2. Give the editor the original reference MusicXML and a working copy of
   output.ly. Correct the entire piece to reproduce the reference meter,
   pickup, barlines, pitched attacks, tied durations and rhythmically
   independent voices. Keep a playable, compilable score. Equivalent tie
   spellings and unfolded repeats are acceptable. Exclude cosmetic layout,
   dynamics and ornaments. Do not replace the score with a conversion of
   the reference.
3. Include reading, listening, editing, compiling and checking in the clock.
   Pause only for unrelated interruptions. The timer counts wall time in
   active intervals. Pause before sleep, keep the system clock stable and
   run only one command per trial at a time. Stop at completion or record
   abandonment at the time limit. Never discard slow or failed attempts.
4. Tally correction operations during editing. Count a single batch action
   once under bulk. For individual edits use meter, bar, duration, move,
   pitch, add, remove, voice or other. Count a multi-field edit once by
   its principal purpose. Do not count navigation or compile commands.
   Counts are reported by the editor. No keystrokes are monitored.
5. A different reviewer compiles the saved work and checks every measure
   against the same reference, including lengths across ties and the
   voice structure. Record acceptance only when the task criteria are met.
   Leave the finished file unchanged. Review is human-attested and its
   time is excluded. The tool checks operator codes and file identities,
   but cannot authenticate participants or judge musical equivalence.

## Recording

Use the directories from the [captured run](validation.md#written-score-replay).
Set CASE to the assigned manifest ID. Run these commands at the indicated
points, not as a batch. Use an empty trials directory for each cohort.

```sh
tool=benchmarks/cases/midi/repair_session.py
trials=.bench/piano-study
trial=$trials/$CASE-p01
python3 "$tool" start "$trial" --bars "$run/bars.json" \
  --run-dir "$run/desktop/$CASE" --case "$CASE" --editor p01
```

Edit the printed work.ly path in place. For a break use
`python3 "$tool" pause "$trial"` and `python3 "$tool" resume "$trial"`.
At the time limit use `python3 "$tool" abandon "$trial"`. For a finished
score supply the actual counts, for example if two durations and one bulk
operation were required, use the following command. Explicitly supply
`--other 0` for an unchanged score.

```sh
python3 "$tool" finish "$trial" --duration 2 --bulk 1
```

After independent review run `python3 "$tool" accept "$trial" --reviewer p02`
or use `reject` for a failed check. Summarize all trials together.

```sh
python3 "$tool" summary "$trials" --bars "$run/bars.json" --run-dir "$run/desktop"
```

A single combined desktop directory also works. Repeat --run-dir for
separate batches. The tool replays the event logs, checks the report,
original and final hashes and rejects mixed routes or duplicate attempts.
If the written run used --captures it also requires the exact desktop
results hash for each performance.

Report selected, eligible, attempted and accepted case counts together
with the numbers of editors, open, paused, abandoned, pending, rejected
and accepted trials. Eligibility requires written reference counts.
Report abandonment time alongside medians of active seconds per unfolded
reference measure, seconds per 100 reference attacks and actions per 100
reference attacks. Each accepted trial has equal weight. Medians are null
without accepted trials. Report them as conditional on completion and
review, since failures and exclusions can bias results toward easier tasks.
Automated note edit estimates must remain separate from these observations.
