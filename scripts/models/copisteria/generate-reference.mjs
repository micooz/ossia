// Generate a real-page comparison fixture from the pinned MusicOCR runner.
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [runnerArg, modelDir, imagePath, outputDir] = process.argv.slice(2);
if (!runnerArg || !modelDir || !imagePath || !outputDir) {
  throw new Error('usage: node generate-reference.mjs RUNNER MODEL_DIR IMAGE.png OUTPUT_DIR');
}
const runner = resolve(runnerArg);
const load = (path) => import(pathToFileURL(resolve(runner, path)).href);
const { loadModels, loadGrayPng } = await load('scripts/copisteria-node.mjs');
const { detectPage } = await load('src/pipeline/copisteria/detect.js');
const { read } = await load('src/pipeline/copisteria/read.js');
const { missedBarLines } = await load('src/pipeline/copisteria/revise.js');
const { pageArrays } = await load('src/pipeline/copisteria/features.js');
const { planParts, alignSystems, barState, events, voices, write } = await load(
  'src/pipeline/copisteria/write.js',
);
const page = loadGrayPng(resolve(imagePath));
const { models, meta } = await loadModels('28m', resolve(modelDir));
const detected = await detectPage(page.gray, page.width, page.height, models, meta);
const result = await read(detected.dets, page.width, page.height, models, meta, {
  gray: { data: page.gray, width: page.width, height: page.height },
});
const tokens = [...result.tok].map(([i, reading]) => ({
  cls: result.layout.syms[i].cls,
  box: result.layout.syms[i].box,
  staff: result.layout.syms[i].staff,
  bar: result.layout.syms[i].bar,
  reading,
}));
const features = pageArrays(result.layout);
const arrays = Object.fromEntries(
  Object.entries(features).map(([key, value]) => [
    key,
    ArrayBuffer.isView(value) ? Array.from(value) : value,
  ]),
);
const measureStates = result.layout.staves.map((staff, staffIndex) => {
  let state = { key: 0, time: '4/4', clef: 'G2' };
  return staff.bars.map((_, bar) => {
    state = barState(result, staffIndex, bar, state);
    return state;
  });
});
const measureVoices = result.layout.staves.map((staff, staffIndex) =>
  staff.bars.map((_, bar) => {
    const state = measureStates[staffIndex][bar];
    const [items] = events(result, staffIndex, bar, state.clef, state.key);
    const grouped = voices(items, staff.sp, true);
    return Object.fromEntries(
      [...grouped].map(([voice, list]) => [
        voice,
        list.map((item) => ({
          box: item.si < 0 ? null : result.layout.syms[item.si].box,
          kind: item.kind,
          duration: [item.dur.n, item.dur.d],
          tuplet: item.tup,
          tupletMark: item.tupletMark,
          chord: item.chord,
          onset: item.onset,
          marks: item.marks,
        })),
      ]),
    );
  }),
);
const measureAnnotations = result.layout.staves.map((staff, staffIndex) =>
  staff.bars.map((_, bar) => {
    const state = measureStates[staffIndex][bar];
    const [, directions, marks] = events(result, staffIndex, bar, state.clef, state.key);
    return { directions, ...marks };
  }),
);
const written = write(result, { noteIds: true });
const openingTime = written.match(
  /<time\b[^>]*>\s*<beats>(\d+)<\/beats>\s*<beat-type>(\d+)<\/beat-type>/,
);
const openingHeads = result.layout.systems[0].staves
  .map((staff) => result.tok.get(result.layout.staves[staff].bars[0]))
  .filter((reading) => reading?.time_p);
const savedMeterProbabilities = openingHeads.map((reading) => reading.time_p);
const alternativeMeterProbabilities = Array(24).fill(0.00001);
alternativeMeterProbabilities[5] = 0.55;
alternativeMeterProbabilities[9] = 0.45;
for (const reading of openingHeads) reading.time_p = alternativeMeterProbabilities;
const alternateWritten = write(result);
for (let i = 0; i < openingHeads.length; i++) openingHeads[i].time_p = savedMeterProbabilities[i];
const alternativeTime = alternateWritten.match(
  /<time\b[^>]*>\s*<beats>(\d+)<\/beats>\s*<beat-type>(\d+)<\/beat-type>/,
);
const writtenTies = [...written.matchAll(/<note\b[^>]*\bid="sym-(\d+)"[^>]*>([\s\S]*?)<\/note>/g)]
  .map(([, index, body]) => ({
    box: result.layout.syms[Number(index)].box,
    start: /<tie\s+type="start"/.test(body),
    stop: /<tie\s+type="stop"/.test(body),
  }))
  .filter((entry) => entry.start || entry.stop);
const writtenSlurs = [
  ...written.matchAll(/<note\b[^>]*\bid="sym-(\d+)"[^>]*>([\s\S]*?)<\/note>/g),
].flatMap(([, index, body]) =>
  [...body.matchAll(/<slur\s+type="(start|stop)"\s+number="(\d+)"/g)].map(([, type, number]) => ({
    box: result.layout.syms[Number(index)].box,
    type,
    number: Number(number),
  })),
);
const writtenBeams = [
  ...written.matchAll(/<note\b[^>]*\bid="sym-(\d+)"[^>]*>([\s\S]*?)<\/note>/g),
].flatMap(([, index, body]) =>
  [...body.matchAll(/<beam\s+number="(\d+)"[^>]*>([^<]+)<\/beam>/g)].map(([, number, value]) => ({
    box: result.layout.syms[Number(index)].box,
    number: Number(number),
    value,
  })),
);
const writtenArpeggios = [
  ...written.matchAll(/<note\b[^>]*\bid="sym-(\d+)"[^>]*>([\s\S]*?)<\/note>/g),
]
  .filter(([, , body]) => /<arpeggiate\b/.test(body))
  .map(([, index]) => ({ box: result.layout.syms[Number(index)].box }));
arrays.items = arrays.sym.map((i) => ({
  cls: result.layout.syms[i].cls,
  box: result.layout.syms[i].box,
  barBox:
    result.layout.syms[
      result.layout.staves[result.layout.syms[i].staff].bars[result.layout.syms[i].bar]
    ].box,
}));
mkdirSync(outputDir, { recursive: true });
writeFileSync(resolve(outputDir, 'written.musicxml'), written);
writeFileSync(resolve(outputDir, 'gray.bin'), page.gray);
writeFileSync(resolve(outputDir, 'features.json'), JSON.stringify(arrays));
writeFileSync(
  resolve(outputDir, 'reference.json'),
  JSON.stringify({
    width: page.width,
    height: page.height,
    detectorSize: detected.imgsz,
    ink: result.layout.ink,
    missedCuts: missedBarLines(result),
    staves: result.layout.staves.length,
    systems: result.layout.systems.length,
    layoutStaves: result.layout.staves.map((staff) => ({
      top: staff.y0,
      bottom: staff.y1,
      spacing: staff.sp,
      left: staff.x0,
      right: staff.x1,
      system: staff.system,
      position: staff.pos,
      bars: staff.bars.map((i) => ({
        box: result.layout.syms[i].box,
        synthetic: result.layout.syms[i].synthetic,
      })),
    })),
    layoutSystems: result.layout.systems.map((system) => ({
      staves: system.staves,
      columns: system.columns,
    })),
    plans: planParts(result).map((plan) => plan.staves),
    placements: alignSystems(result, planParts(result)).map((place) => Object.fromEntries(place)),
    measureStates,
    measureVoices,
    measureAnnotations,
    writtenTies,
    writtenSlurs,
    writtenBeams,
    writtenArpeggios,
    openingMeter: openingTime ? `${openingTime[1]}/${openingTime[2]}` : null,
    alternativeMeter: alternativeTime ? `${alternativeTime[1]}/${alternativeTime[2]}` : null,
    alternativeMeterProbabilities,
    tokens,
  }),
);
console.log(
  `${imagePath}: ${page.width}x${page.height}, ${tokens.length} tokens, ink=${result.layout.ink}`,
);
