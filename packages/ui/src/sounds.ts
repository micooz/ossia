import type { SampleInstrument, UiLanguage } from './generated/protocol.ts';
import { translate, type MessageKey } from './i18n.tsx';

export const soundNames: Record<SampleInstrument, MessageKey> = {
  piano: 'samplePiano',
  guitar: 'sampleGuitar',
  ukulele: 'sampleUkulele',
  harp: 'sampleHarp',
  violin: 'sampleViolin',
  viola: 'sampleViola',
  cello: 'sampleCello',
  contrabass: 'sampleContrabass',
  strings: 'sampleStrings',
  piccolo: 'samplePiccolo',
  flute: 'sampleFlute',
  oboe: 'sampleOboe',
  clarinet: 'sampleClarinet',
  bassoon: 'sampleBassoon',
  horn: 'sampleHorn',
  trumpet: 'sampleTrumpet',
  trombone: 'sampleTrombone',
  tuba: 'sampleTuba',
  celesta: 'sampleCelesta',
  timpani: 'sampleTimpani',
  glockenspiel: 'sampleGlockenspiel',
  xylophone: 'sampleXylophone',
  marimba: 'sampleMarimba',
  vibraphone: 'sampleVibraphone',
  tubularbells: 'sampleTubularBells',
  drums: 'sampleDrums',
  erhu: 'sampleErhu',
  guzheng: 'sampleGuzheng',
};

export const soundReasons = {
  disabled: 'soundDisabled',
  missing: 'soundMissing',
  damaged: 'soundDamaged',
} as const satisfies Record<string, MessageKey>;

/** Share the same actionable explanation for streaming playback and exported WAV jobs. */
export function soundWarning(
  language: UiLanguage,
  problems: Partial<Record<SampleInstrument, keyof typeof soundReasons>>,
) {
  const messages = Object.entries(problems).map(
    ([key, reason]) =>
      translate(language, soundNames[key as SampleInstrument]) +
      ' (' +
      translate(language, soundReasons[reason]) +
      ')',
  );
  return messages.length
    ? messages.join(', ') + ' · ' + translate(language, 'soundGuide')
    : undefined;
}

export function soundJobWarning(language: UiLanguage, detail: unknown) {
  if (
    !detail ||
    typeof detail !== 'object' ||
    !('reason' in detail) ||
    detail.reason !== 'sounds-unavailable' ||
    !('sounds' in detail)
  )
    return;
  const sounds = detail.sounds;
  if (!sounds || typeof sounds !== 'object') return;
  const problems: Partial<Record<SampleInstrument, keyof typeof soundReasons>> = {};
  for (const id of Object.keys(soundNames) as SampleInstrument[]) {
    const action = Reflect.get(sounds, id);
    if (action === 'download') problems[id] = 'missing';
    if (action === 'enable') problems[id] = 'disabled';
    if (action === 'repair') problems[id] = 'damaged';
  }
  return soundWarning(language, problems);
}
