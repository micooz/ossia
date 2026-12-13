// Audit the same staff hit targets as the editor, including split intervals
// (e.g. a grace note and its principal note in one measure).
import { readFileSync } from 'node:fs';

import { auditSelection } from '../../../scripts/verify/selection-audit.mjs';

const bundle = JSON.parse(readFileSync(0, 'utf8'));
const { cells, clicks, issues } = auditSelection(bundle);
const staffMeasures = bundle.selection.staves.map(() => []);
for (const {
  staffIndex,
  target: { locator },
} of clicks) {
  const numbers = staffMeasures[staffIndex];
  if (locator.measureStart !== locator.measureEnd || !numbers) {
    issues.push({ kind: 'unexpected-measure-range', locator });
    continue;
  }
  if (numbers.at(-1) !== locator.measureStart) numbers.push(locator.measureStart);
}

console.log(
  JSON.stringify({
    source_count: bundle.selection.measureCount,
    source_error: bundle.selection.measureCountError,
    layout: bundle.layout.columns.map((c) => [c.measureStart, c.measureEnd]),
    playback: bundle.playback.systems.map((s) => [s.measureStart, s.measureEnd]),
    intervals: cells,
    clickable: clicks.length,
    staff_measures: staffMeasures,
    issues,
  }),
);
