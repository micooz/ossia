import type { PlaybackNote, SampleInstrument, UiLanguage } from '../generated/protocol.ts';
import { type soundReasons, soundWarning } from '../sounds.ts';
import { reportBrowserFailure } from './utils/diagnostics.ts';

interface Sample {
  name: string;
  pitch: number;
  minVelocity?: number;
  maxVelocity?: number;
  ogg: string;
  mp3: string;
}
interface ChokeGroup {
  targets: number[];
  triggers: number[];
  fadeMs: number;
}
interface Instrument {
  revision?: string;
  unavailable?: keyof typeof soundReasons;
  samples: Sample[];
  gain?: number;
  mapping?: 'nearest' | 'exact';
  oneShot?: boolean;
  releaseMs?: number;
  chokeGroups?: ChokeGroup[];
}
interface AudioCatalog {
  instruments: Record<string, Instrument>;
}
/** Read the current local installation independently of the decoded sample cache. */
export async function soundCatalog(): Promise<AudioCatalog> {
  const url = new URL(`${import.meta.env.BASE_URL}audio/manifest.json`, window.location.href);
  const response = await fetch(url, { cache: 'no-store' });
  if (!response.ok) throw new Error(`audio catalog ${url} failed to load`);
  return response.json();
}
interface AudioState {
  context: AudioContext;
  master: GainNode;
  catalog: AudioCatalog;
  base: URL;
}
interface Bank extends Instrument {
  gain: number;
  buffers: Map<Sample, AudioBuffer>;
}

const MASTER_GAIN = 0.82;

interface Voice {
  source: AudioBufferSourceNode;
  gain: GainNode;
  stopAt?: number;
  choke?: { group: ChokeGroup; part: string; fade: GainNode; stopped?: boolean };
}

// Resolve one root before filtering velocity. Equal-distance ties and takes
// within one layer use catalog order, matching the WAV renderer.
function selectSample(bank: Bank, pitch: number, velocity: number, rotations: Map<Sample, number>) {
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
  const index = rotations.get(first) ?? 0;
  rotations.set(first, index + 1);
  return matches[index % matches.length]!;
}

function contextConstructor() {
  const ctor =
    window.AudioContext ??
    (window as typeof window & { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!ctor) throw new Error('Web Audio is not supported in this browser');
  return ctor;
}

/** Lazily loads the sample banks required by the current score. */
export class ScoreAudio {
  private loaded: AudioState | null = null;
  private loading: Promise<AudioState> | null = null;
  private banks = new Map<SampleInstrument, Promise<Bank>>();
  private voices = new Set<Voice>();
  private rotations = new Map<string, Map<Sample, number>>();
  private generation = 0;

  async load(instruments: readonly SampleInstrument[] = [], language?: UiLanguage) {
    // Piano never changes while the page is open. Keep single-note piano
    // auditions independent of a round trip to the score server.
    if (language && this.loaded && instruments.some((id) => id !== 'piano')) {
      const catalog = await soundCatalog();
      for (const key of this.banks.keys()) {
        const next = catalog.instruments[key];
        if (
          !next ||
          next.unavailable ||
          next.revision !== this.loaded.catalog.instruments[key]?.revision
        )
          this.banks.delete(key);
      }
      this.loaded.catalog = catalog;
    }
    if (!this.loaded) {
      this.loading ??= this.loadCatalog().finally(() => {
        this.loading = null;
      });
      this.loaded = await this.loading;
    }
    const state = this.loaded;
    const unique = [...new Set(instruments)];
    const problems: Partial<Record<SampleInstrument, keyof typeof soundReasons>> = {};
    for (const id of unique) {
      const reason = state.catalog.instruments[id]?.unavailable;
      if (reason) problems[id] = reason;
    }
    const warning = soundWarning(language ?? 'en-US', problems);
    if (warning) throw new Error(warning);
    await Promise.all(unique.map((instrument) => this.bank(state, instrument)));
    return state;
  }

  async resume() {
    const { context } = await this.load();
    if (context.state !== 'running') await context.resume();
  }
  async suspend() {
    if (this.loaded?.context.state === 'running') await this.loaded.context.suspend();
  }
  now() {
    return this.loaded?.context.currentTime ?? 0;
  }

  /** Resume gated samples at the given offset. One-shots only start at their attack. */
  async play(
    pitches: readonly number[],
    start: number,
    duration: number,
    instrument: SampleInstrument,
    exactDuration = false,
    offset = 0,
    attack?: Pick<PlaybackNote, 'partId' | 'velocity'>,
  ) {
    const generation = this.generation;
    const state = this.loaded ?? (await this.load([instrument]));
    const bank = await this.bank(state, instrument);
    if (generation !== this.generation) return;
    const oneShot = bank.oneShot ?? false;
    if (oneShot && offset > 0) return;
    const part = attack?.partId ?? '';
    const velocity = attack?.velocity ?? 80;
    const release = (bank.releaseMs ?? 350) / 1000;
    const when = Math.max(start, state.context.currentTime);
    const length = exactDuration ? duration : Math.max(0.05, duration);
    let rotations = this.rotations.get(part);
    if (!rotations) {
      rotations = new Map();
      this.rotations.set(part, rotations);
    }
    for (const pitch of pitches) {
      const sample = selectSample(bank, pitch, velocity, rotations);
      const dynamics = sample.minVelocity === undefined ? 1 : Math.sqrt(velocity / 127);
      const level = MASTER_GAIN * bank.gain * dynamics;
      const buffer = bank.buffers.get(sample);
      if (!buffer) throw new Error(`missing ${instrument} sample ${sample.name}`);
      const source = state.context.createBufferSource();
      const gain = state.context.createGain();
      source.buffer = buffer;
      source.playbackRate.value = 2 ** ((pitch - sample.pitch) / 12);
      const sampleOffset = offset * source.playbackRate.value;
      if (sampleOffset >= buffer.duration) continue;
      gain.gain.setValueAtTime(level, when);
      if (!oneShot) {
        gain.gain.setValueAtTime(level, when + length);
        gain.gain.exponentialRampToValueAtTime(
          0.001 * bank.gain * dynamics,
          when + length + release,
        );
      }
      source.connect(gain);
      const voice: Voice = { source, gain };
      for (const group of bank.chokeGroups ?? []) {
        if (group.triggers.includes(sample.pitch)) this.choke(group, part, when);
        if (group.targets.includes(sample.pitch)) {
          // Keep the choke independent of a gated sample's release envelope.
          voice.choke = { group, part, fade: state.context.createGain() };
        }
      }
      if (voice.choke) gain.connect(voice.choke.fade).connect(state.master);
      else gain.connect(state.master);
      source.start(when, sampleOffset);
      if (!oneShot) {
        voice.stopAt = when + length + release + 0.02;
        source.stop(voice.stopAt);
      }
      this.voices.add(voice);
      source.onended = () => {
        this.voices.delete(voice);
        source.disconnect();
        gain.disconnect();
        voice.choke?.fade.disconnect();
      };
    }
  }

  private choke(group: ChokeGroup, part: string, when: number) {
    for (const voice of this.voices) {
      const target = voice.choke;
      if (!target || target.stopped || target.group !== group || target.part !== part) continue;
      const end = when + group.fadeMs / 1000;
      target.fade.gain.setValueAtTime(1, when);
      target.fade.gain.linearRampToValueAtTime(0, end);
      // A later stop() replaces the previous one in Web Audio.
      if (voice.stopAt === undefined || end < voice.stopAt) voice.source.stop(end);
      target.stopped = true;
    }
  }

  /** Preserve one-shot tails only at the natural end of the score. */
  stopAll(keepTails = false) {
    this.generation++;
    this.rotations.clear();
    for (const voice of this.voices) {
      if (keepTails && voice.stopAt === undefined) continue;
      voice.source.stop();
      voice.source.disconnect();
      voice.gain.disconnect();
      voice.choke?.fade.disconnect();
      this.voices.delete(voice);
    }
  }

  private async loadCatalog(): Promise<AudioState> {
    let context: AudioContext;
    try {
      context = new (contextConstructor())();
    } catch (error) {
      reportBrowserFailure('audio-init');
      throw error;
    }
    const master = context.createGain();
    master.connect(context.destination);
    const base = new URL(`${import.meta.env.BASE_URL}audio/`, window.location.href);
    try {
      const catalog = await soundCatalog();
      return { context, master, catalog, base };
    } catch (error) {
      reportBrowserFailure('audio-init');
      await context.close().catch(() => {});
      throw error;
    }
  }

  private bank(state: AudioState, instrument: SampleInstrument) {
    let promise = this.banks.get(instrument);
    if (!promise) {
      promise = (async () => {
        const entry = state.catalog.instruments[instrument];
        const samples = entry?.samples;
        const gain = entry?.gain ?? 1;
        if (!Number.isFinite(gain) || gain <= 0)
          throw new Error(`invalid ${instrument} sample gain`);
        if (!entry || !Array.isArray(samples) || !samples.length)
          throw new Error(`invalid ${instrument} sample catalog`);
        if (entry.mapping !== undefined && entry.mapping !== 'nearest' && entry.mapping !== 'exact')
          throw new Error(`invalid ${instrument} sample mapping`);
        const audio = document.createElement('audio');
        const extension = audio.canPlayType('audio/ogg; codecs="vorbis"') ? 'ogg' : 'mp3';
        const buffers = new Map<Sample, AudioBuffer>();
        await Promise.all(
          samples.map(async (sample) => {
            const url = new URL(sample[extension], state.base);
            if (entry.revision) url.searchParams.set('v', entry.revision);
            const response = await fetch(url);
            if (!response.ok) throw new Error(`${instrument} sample ${url} failed to load`);
            try {
              buffers.set(
                sample,
                await state.context.decodeAudioData(await response.arrayBuffer()),
              );
            } catch (error) {
              throw new Error(`cannot decode ${instrument} sample ${url}: ${String(error)}`);
            }
          }),
        );
        return { ...entry, samples, buffers, gain };
      })().catch((error) => {
        reportBrowserFailure('audio-sample');
        this.banks.delete(instrument);
        throw error;
      });
      this.banks.set(instrument, promise);
    }
    return promise;
  }
}

export const scoreAudio = new ScoreAudio();
