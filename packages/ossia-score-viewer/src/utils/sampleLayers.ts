import type { PlaybackNote, SampleInstrument } from '../generated/protocol.ts';
import type { soundReasons } from '../sounds.ts';

/** One recording at its root pitch, with optional velocity and calibration metadata. */
export interface Sample {
  correlationToNext?: number;
  name: string;
  pitch: number;
  gain?: number;
  minVelocity?: number;
  maxVelocity?: number;
  ogg: string;
  mp3: string;
}
/** Trigger and target sets for instruments with mutually exclusive sounds. */
export interface ChokeGroup {
  targets: number[];
  triggers: number[];
  fadeMs: number;
}
/** Sound bank manifest entry. Only calibrated piano recordings declare velocity anchors. */
export interface Instrument {
  pianoVelocities?: [number, number, number];
  revision?: string;
  unavailable?: keyof typeof soundReasons;
  samples: Sample[];
  gain?: number;
  mapping?: 'nearest' | 'exact';
  oneShot?: boolean;
  releaseMs?: number;
  chokeGroups?: ChokeGroup[];
}
/** Playback fields that affect sample choice and levels. */
export type Attack = Pick<PlaybackNote, 'partId' | 'velocity' | 'tremolo'>;
/** Per-part round robin counters for repeated takes. */
export type Rotations = Map<string, Map<Sample, number>>;

// Match ossia-engine/audio/layers.rs. Halve amplitude every 32 velocity steps below
// forte on plain and level-matched piano recordings, leaving the loudest attacks unchanged.
const PIANO_FORTE = 96;
const PIANO_HALF_GAIN_STEPS = 32;

// Resolve one root before filtering velocity. Equal-distance ties and takes
// within one layer use catalog order, matching the WAV renderer.
function selectSample(
  bank: Instrument,
  pitch: number,
  velocity: number,
  part: string,
  counters: Rotations,
) {
  const root =
    bank.mapping === 'exact'
      ? pitch
      : bank.samples.reduce((best, candidate) =>
          Math.abs(candidate.pitch - pitch) < Math.abs(best.pitch - pitch) ? candidate : best,
        ).pitch;
  const matches = bank.samples.filter((sample) => {
    if (sample.pitch !== root) return false;
    const { minVelocity: low, maxVelocity: high } = sample;
    if (low === undefined && high === undefined) return true;
    return (
      low !== undefined &&
      high !== undefined &&
      low >= 1 &&
      high <= 127 &&
      low <= velocity &&
      velocity <= high
    );
  });
  const first = matches[0];
  if (!first) throw new Error(`missing sample for MIDI key ${pitch}, velocity ${velocity}`);
  if (matches.length === 1) return first;
  let rotations = counters.get(part);
  if (!rotations) {
    rotations = new Map();
    counters.set(part, rotations);
  }
  const index = rotations.get(first) ?? 0;
  rotations.set(first, index + 1);
  return matches[index % matches.length]!;
}

function pianoLayers(
  centers: [number, number, number],
  velocity: number | undefined,
  select: (v: number) => Sample,
) {
  const [soft, middle, loud] = centers;
  if (
    centers.length !== 3 ||
    !centers.every(Number.isInteger) ||
    !(soft > 0 && soft < middle && middle < loud && loud <= 127)
  )
    throw new Error('invalid piano velocity centers');
  const v = Math.min(loud, Math.max(soft, velocity ?? middle));
  if (v === soft || v === middle || v === loud) return [{ sample: select(v), gain: 1 }];
  const [lo, hi] = v < middle ? ([soft, middle] as const) : ([middle, loud] as const);
  const lower = select(lo);
  const correlation = lower.correlationToNext;
  if (typeof correlation !== 'number' || !(correlation >= 0 && correlation <= 1))
    throw new Error(`invalid piano correlation at MIDI key ${lower.pitch}`);
  // Normalize the power of the weighted sum using the recorded pair's correlation.
  const t = (v - lo) / (hi - lo);
  const rms = Math.sqrt(1 - 2 * (1 - correlation) * t * (1 - t));
  return [
    { sample: lower, gain: (1 - t) / rms },
    { sample: select(hi), gain: t / rms },
  ];
}

/** Resolve the exact recordings and relative levels used by preload and playback. */
export function sampleLayers(
  bank: Instrument,
  instrument: SampleInstrument,
  pitch: number,
  attack: Attack | undefined,
  counters: Rotations,
) {
  const velocity = attack?.velocity ?? 80;
  if (!(velocity >= 1 && velocity <= 127)) throw new Error(`invalid velocity ${velocity}`);
  const select = (v: number) => selectSample(bank, pitch, v, attack?.partId ?? '', counters);
  const centers = instrument === 'piano' ? bank.pianoVelocities : undefined;
  const layers = centers
    ? pianoLayers(centers, attack?.velocity, select)
    : [{ sample: select(velocity), gain: 1 }];
  let dynamics = Math.sqrt(velocity / 127);
  // Tremolo compensates for the square-root curve. Ordinary uncalibrated
  // velocity layers already carry their own recorded dynamics.
  if (
    instrument === 'piano' &&
    !attack?.tremolo &&
    attack?.velocity !== undefined &&
    (centers || layers[0]!.sample.minVelocity === undefined)
  ) {
    dynamics *= 2 ** (Math.min(velocity - PIANO_FORTE, 0) / PIANO_HALF_GAIN_STEPS);
  }
  for (const layer of layers) {
    const { gain = 1 } = layer.sample;
    if (!Number.isFinite(gain) || gain <= 0) throw new Error(`invalid ${instrument} sample gain`);
    layer.gain *= gain * dynamics;
  }
  return layers;
}
