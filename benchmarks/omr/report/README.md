# OMR report

[copisteria-baseline.json](copisteria-baseline.json) is the current Copisteria scan-to-score baseline;
[collabscore-routes.json](collabscore-routes.json) records the service, input variant and
converter probes. Its Copisteria original-input run was measured separately;
compare provenance before using it to assess a change in the baseline. The
separate [MusicXML conversion report](../../musicxml/report/converter-fixtures.json)
contains the standalone converter comparison. The JSON files are the source of
measured results and provenance; see the [runner guide](../README.md) for
metrics, inputs and limitations.

[enhancement-routes.json](enhancement-routes.json) records single-page x2 and
x4 enhancement probes across the three local services. These are exploratory
results, including failures, and do not establish general model quality.
The two x4 homr attempts before warning normalization failed import
confirmation; the fixed executable completed the case, but its runner then
exited nonzero while removing the temporary backend directory. The fixed run
has a different executable hash; these runs are not a strict same-executable
comparison. Audiveris was run without installed OCR languages in these probes.

The [expanded x4 probes](expanded-x4.json) use the other four CollabScore
pages with each local service. They extend model coverage on the existing
five-page set; they do not add independent works. The runs overlap in time and
do not establish comparative inference speed.

[resize-2x-comparison.json](resize-2x-comparison.json) records the controlled
three-service run on the same derived scans. Its failed and unscored cases
remain in the results. Audiveris R165_1 failed during recognition with an
internal exception; inspect the retained run diagnostics for details.

## Reference review

[reference-audit.json](reference-audit.json) records the machine-checked
inputs and page mapping. Against the scans, the first vocal measure of C010_0
was checked for the three quarter notes G4, G4, A4; the first vocal measure of
C035_0 was checked for its rests and final sixteenth-note A4. These spot checks
do not verify accompaniment, other measures or other notation. The other pages
and the full references have not been independently checked note by note.
All samples are development or previously seen material, with unknown model
training overlap; they are not an independent holdout set.

## Manual review

The visual spot check of C036_0 found the main staves present but the title,
lyrics and tempo text absent. The review did not compare every note. The
reviewed LilyPond source has SHA-256
`90051f9bb3fc7b21452f59c7ecfe23b1c545677feafd6451bcf754064aebc55e`.

Audiveris diagnostics for the original scans reported insufficient staff-line
spacing. The original and 2× Copisteria and homr comparisons include rescored
playback for R165_1. The reference MIDI omits out-of-range key signature
metadata and retains the sounding notes used by the scorer. The Audiveris 2×
retry for R165_1 still failed during recognition.

The recorded runs used a dirty workspace, so their Git commit alone does not
reconstruct the executable. The service comparison ran concurrently and does
not support a timing comparison. Some input-variant and converter probes used
different runner or derivation hashes; interpret them as diagnostic probes.
The samples are development or previously seen examples, their references have
not all been checked against the scans, and model training overlap is unknown.
