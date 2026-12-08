import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [runner, reference, rendered, measuresText, quartersText, startText = '0'] =
  process.argv.slice(2);
const measures = Number(measuresText);
const quarters = Number(quartersText);
const start = Number(startText);
if (
  !runner ||
  !reference ||
  !rendered ||
  !Number.isInteger(measures) ||
  measures <= 0 ||
  !Number.isFinite(quarters) ||
  quarters <= 0 ||
  !Number.isFinite(start) ||
  start < 0
) {
  throw new Error(
    'usage: node score-rendered-midi.mjs RUNNER REFERENCE.mid RENDERED.midi MEASURES QUARTERS_PER_MEASURE [REFERENCE_START_QUARTERS]',
  );
}
const moduleUrl = (name) => pathToFileURL(resolve(runner, 'scripts/eval', name)).href;
const { parseMidi } = await import(moduleUrl('midi.mjs'));
const { scorePage } = await import(moduleUrl('score.mjs'));
const ref = parseMidi(readFileSync(reference));
const pred = parseMidi(readFileSync(rendered));
const referenceTracks = ref.tracks.filter((track) => track.notes.length);
const renderedTracks = pred.tracks.filter((track) => track.notes.length);
if (referenceTracks.length !== 2 || renderedTracks.length !== 2) {
  throw new Error('expected exactly two nonempty tracks in each MIDI file');
}
const notes = (track, tpq, start, end) =>
  track.notes
    .filter((note) => note.tick >= start * tpq && note.tick < end * tpq)
    .map((note) => ({ t: note.tick / tpq - start, pitch: note.pitch }));
console.log(
  JSON.stringify(
    scorePage(
      referenceTracks.map((track) =>
        notes(track, ref.ticksPerQuarter, start, start + measures * quarters),
      ),
      renderedTracks.map((track) => notes(track, pred.ticksPerQuarter, 0, Infinity)),
    ),
    null,
    2,
  ),
);
