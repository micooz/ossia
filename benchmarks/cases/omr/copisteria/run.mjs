import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const [dataset, runner, model, worker, engine, output] = process.argv
  .slice(2)
  .map((value) => resolve(value));
if (process.argv.length !== 8) {
  throw new Error('usage: node run.mjs DATASET RUNNER MODEL_DIR WORKER ENGINE_DIR NEW_OUTPUT_DIR');
}
const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../../..');
const manifest = JSON.parse(
  readFileSync(resolve(root, 'benchmarks/cases/omr/copisteria/samples.json')),
);
for (const [file, expected] of [
  ['copista-28m-trunk.onnx', '28a60e3d85b15679ebc2cbd854db289a5525887ad2e843ed52f1cd624f238f92'],
  ['copista-28m-verifier.onnx', 'ead2cc870293504ebd2a3de9ba64b598b285306cae6fae84163c60a71d4d6ba5'],
  ['copista-evidence.onnx', '37257aacbfab45243fe47fd24d22cee4d0e24e69c78e06e2736fb9e55fcac847'],
  ['copista-meta.json', '4a378ecf378b3a90f4885b56af6c661c87cada5b5384ab65dacd74ff308de3e4'],
]) {
  if (
    createHash('sha256')
      .update(readFileSync(resolve(model, file)))
      .digest('hex') !== expected
  ) {
    throw new Error(`model hash mismatch: ${file}`);
  }
}
const require = createRequire(resolve(runner, 'package.json'));
const verovio = require('verovio');
await new Promise((done) => {
  verovio.module.onRuntimeInitialized = done;
});
const toolkit = new verovio.toolkit();
toolkit.setOptions({ pageWidth: 2100, pageHeight: 2970, scale: 40, breaks: 'auto' });
mkdirSync(output);
const results = [];
for (const sample of manifest.samples) {
  const input = resolve(dataset, sample.path, 'xml_score.musicxml');
  const source = readFileSync(input);
  if (createHash('sha256').update(source).digest('hex') !== sample.sha256) {
    throw new Error(`reference hash mismatch: ${sample.id}`);
  }
  const dir = resolve(output, sample.id);
  mkdirSync(dir);
  if (!toolkit.loadData(source.toString())) throw new Error(`cannot load ${sample.id}`);
  const svg = toolkit.renderToSVG(1, {});
  const measures = (svg.match(/class="measure"/g) ?? []).length;
  if (measures !== sample.measures) throw new Error(`page measure count changed: ${sample.id}`);
  writeFileSync(resolve(dir, 'page.svg'), svg);
  const run = (command, args, name) => {
    const result = spawnSync(command, args, { encoding: 'utf8' });
    writeFileSync(resolve(dir, `${name}.log`), `${result.stdout ?? ''}\n${result.stderr ?? ''}`);
    if (result.error || result.status !== 0)
      throw result.error ?? new Error(`${name} failed: ${sample.id}`);
    return result.stdout;
  };
  run(
    'rsvg-convert',
    ['-w', '1700', '-b', 'white', '-o', resolve(dir, 'page.png'), resolve(dir, 'page.svg')],
    'raster',
  );
  run(
    worker,
    ['__copisteria_worker', model, resolve(dir, 'recognized.musicxml'), resolve(dir, 'page.png')],
    'recognition',
  );
  for (const [kind, xml] of [
    ['reference', input],
    ['recognized', resolve(dir, 'recognized.musicxml')],
  ]) {
    const ly = resolve(dir, `${kind}.ly`);
    run(resolve(engine, 'bin/musicxml2ly'), ['-o', ly, xml], `${kind}-convert`);
    const sourceLy = readFileSync(ly, 'utf8');
    if (!sourceLy.includes('\\layout {}')) throw new Error(`missing LilyPond layout: ${sample.id}`);
    writeFileSync(ly, sourceLy.replace('\\layout {}', '\\layout {}\n  \\midi { \\tempo 4 = 100 }'));
    run(
      resolve(engine, 'bin/lilypond'),
      ['-dno-print-pages', '-o', resolve(dir, kind), ly],
      `${kind}-render`,
    );
  }
  const score = run(
    process.execPath,
    [
      resolve(root, 'packages/ossia-models/src/copisteria/scripts/score-rendered-midi.mjs'),
      runner,
      resolve(dir, 'reference.midi'),
      resolve(dir, 'recognized.midi'),
      String(sample.measures),
      String(sample.quarters / sample.measures),
    ],
    'score',
  );
  results.push({ id: sample.id, ...JSON.parse(score) });
  console.log(JSON.stringify(results.at(-1)));
}
writeFileSync(resolve(output, 'results.json'), `${JSON.stringify(results, null, 2)}\n`);
