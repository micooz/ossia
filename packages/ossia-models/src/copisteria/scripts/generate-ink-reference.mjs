// Capture the pinned runner's ink-layout preprocessing stages.
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [runnerArg, modelDir, imagePath, outputDir] = process.argv.slice(2);
if (!runnerArg || !modelDir || !imagePath || !outputDir) {
  throw new Error('usage: node generate-ink-reference.mjs RUNNER MODEL_DIR IMAGE.png OUTPUT_DIR');
}
const runner = resolve(runnerArg);
const load = (path) => import(pathToFileURL(resolve(runner, path)).href);
const { loadModels, loadGrayPng } = await load('scripts/copisteria-node.mjs');
const { detectPage } = await load('src/pipeline/copisteria/detect.js');
const { unframe, cleanPage } = await load('src/pipeline/copisteria/ink.js');
const { merge, inkStavesFrom, inkStaves } = await load('src/pipeline/copisteria/front.js');
const { read } = await load('src/pipeline/copisteria/read.js');
const page = loadGrayPng(resolve(imagePath));
const { models, meta } = await loadModels('28m', resolve(modelDir));
const detected = await detectPage(page.gray, page.width, page.height, models, meta);
const syms = merge(detected.dets);
const unframed = unframe({ data: page.gray, width: page.width, height: page.height });
const cleaned = cleanPage(unframed);
const snapshot = (staves) =>
  staves?.map((staff) => ({
    top: staff.y0,
    bottom: staff.y1,
    spacing: staff.sp,
    left: staff.x0,
    right: staff.x1,
    lineLeft: staff.lineX0 ?? null,
    bars: staff.bars.map((i) => syms[i].box),
  })) ?? null;
const raw = snapshot(inkStavesFrom(unframed, syms));
const cleanedStaves = snapshot(inkStavesFrom(cleaned, syms));
const selected = snapshot(inkStaves(unframed, syms));
const forcedX = 255;
const revised = await read(detected.dets, page.width, page.height, models, meta, {
  gray: { data: page.gray, width: page.width, height: page.height },
  cuts: { 0: [forcedX] },
});
mkdirSync(outputDir, { recursive: true });
writeFileSync(resolve(outputDir, 'clean.bin'), cleaned.data);
writeFileSync(
  resolve(outputDir, 'ink-reference.json'),
  JSON.stringify({
    raw,
    cleaned: cleanedStaves,
    selected,
    forcedX,
    forcedSystems: revised.layout.systems.map((s) => ({ staves: s.staves, columns: s.columns })),
    forcedStaves: revised.layout.staves.map((s) => ({
      bars: s.bars.map((i) => revised.layout.syms[i].box),
    })),
  }),
);
console.log(
  `raw=${raw?.length ?? 0} clean=${cleanedStaves?.length ?? 0} selected=${selected?.length ?? 0}`,
);
