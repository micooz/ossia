import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

if (process.argv.length !== 7) {
  throw new Error('usage: node run-endings.mjs DATASET RUNNER MODEL_DIR WORKER NEW_OUTPUT_DIR');
}
const [dataset, runner, model, worker, output] = process.argv.slice(2).map((v) => resolve(v));
const here = dirname(fileURLToPath(import.meta.url));
const manifest = JSON.parse(readFileSync(resolve(here, 'ending-samples.json')));
for (const [name, hash] of [
  ['copista-28m-trunk.onnx', '28a60e3d85b15679ebc2cbd854db289a5525887ad2e843ed52f1cd624f238f92'],
  ['copista-28m-verifier.onnx', 'ead2cc870293504ebd2a3de9ba64b598b285306cae6fae84163c60a71d4d6ba5'],
  ['copista-evidence.onnx', '37257aacbfab45243fe47fd24d22cee4d0e24e69c78e06e2736fb9e55fcac847'],
  ['copista-meta.json', '4a378ecf378b3a90f4885b56af6c661c87cada5b5384ab65dacd74ff308de3e4'],
]) {
  if (
    createHash('sha256')
      .update(readFileSync(resolve(model, name)))
      .digest('hex') !== hash
  ) {
    throw new Error(`model hash mismatch: ${name}`);
  }
}
const verovio = createRequire(resolve(runner, 'package.json'))('verovio');
await new Promise((done) => {
  verovio.module.onRuntimeInitialized = done;
});
const toolkit = new verovio.toolkit();
toolkit.setOptions({ pageWidth: 2100, pageHeight: 2970, scale: 40, breaks: 'auto' });
mkdirSync(output);
const results = [];
for (const sample of manifest.samples) {
  const source = readFileSync(resolve(dataset, sample.path));
  if (createHash('sha256').update(source).digest('hex') !== sample.sha256) {
    throw new Error(`reference hash mismatch: ${sample.id}`);
  }
  if (!toolkit.loadData(source.toString())) throw new Error(`cannot load ${sample.id}`);
  const svg = toolkit.renderToSVG(1, {});
  const measures = (svg.match(/class="measure"/g) ?? []).length;
  if (measures !== sample.pageMeasures) throw new Error(`page measure count changed: ${sample.id}`);
  const base = resolve(output, sample.id);
  writeFileSync(`${base}.svg`, svg);
  const raster = spawnSync(
    'rsvg-convert',
    ['-w', '1700', '-b', 'white', '-o', `${base}.png`, `${base}.svg`],
    { encoding: 'utf8' },
  );
  if (raster.error || raster.status !== 0) throw raster.error ?? new Error(raster.stderr);
  const recognition = spawnSync(
    worker,
    ['__copisteria_worker', model, `${base}.xml`, `${base}.png`],
    { encoding: 'utf8' },
  );
  if (recognition.error) throw recognition.error;
  const result = { id: sample.id, status: recognition.status, error: recognition.stderr.trim() };
  if (recognition.status === 0) {
    const compare = spawnSync(
      'python3',
      [
        resolve(here, 'compare-endings.py'),
        resolve(dataset, sample.path),
        `${base}.xml`,
        String(sample.pageMeasures),
      ],
      { encoding: 'utf8' },
    );
    if (compare.error || compare.status !== 0) throw compare.error ?? new Error(compare.stderr);
    result.markers = JSON.parse(compare.stdout);
  }
  results.push(result);
  console.log(JSON.stringify(result));
}
writeFileSync(resolve(output, 'results.json'), `${JSON.stringify(results, null, 2)}\n`);
