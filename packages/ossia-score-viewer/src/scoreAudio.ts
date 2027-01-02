import type { Reverb, SampleInstrument, UiLanguage } from './generated/protocol.ts';
import { type soundReasons, soundWarning } from './sounds.ts';
import { cachedRequest, LruCache } from './utils/cache.ts';
import { reportBrowserFailure, documentIdFromLocation } from './utils/diagnostics.ts';
import { createPianoSpace } from './utils/pianoSpace.ts';
import type { Stage } from './utils/playbackSounds.ts';
import { ReverbBus } from './utils/reverb.ts';
import {
  sampleLayers,
  type Sample,
  type ChokeGroup,
  type Instrument,
  type Attack,
  type Rotations,
} from './utils/sampleLayers.ts';

interface AudioCatalog {
  instruments: Record<string, Instrument>;
}
/** Read the current local installation independently of the decoded sample cache. */
export async function soundCatalog(base?: URL): Promise<AudioCatalog> {
  const url = new URL(
    'manifest.json',
    base ?? new URL(`${import.meta.env.BASE_URL}audio/`, window.location.href),
  );
  const response = await fetch(url, { cache: 'no-store' });
  if (!response.ok) throw new Error(`audio catalog ${url} failed to load`);
  return response.json();
}
interface AudioState {
  context: AudioContext;
  master: GainNode;
  pianoSpace?: ConvolverNode;
  room?: ConvolverNode;
  late: ReverbBus;
  catalog: AudioCatalog;
  base: URL;
  format: 'ogg' | 'mp3';
}
interface Bank extends Instrument {
  gain: number;
}

/** One attack to prepare before starting the audio clock. */
export interface SampleRequest {
  instrument: SampleInstrument;
  pitch: number;
  note?: Attack;
  offset?: number;
}

const CACHE_BYTES = 96 * 1024 * 1024;
const LAYERED_CACHE_BYTES = 128 * 1024 * 1024;
const AUDITION_CATALOG_MS = 3000;
const MASTER_GAIN = 0.82;
interface Voice {
  source: AudioBufferSourceNode;
  gain: GainNode;
  when: number;
  envelope?: {
    end: number;
    release: number;
    level: number;
    ramp?: { start: number; level: number };
  };
  stopAt?: number;
  boundary?: { fade: GainNode; time: number };
  choke?: { group: ChokeGroup; part: string; fade: GainNode; start?: number };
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
  private readonly base?: URL;

  constructor(base?: URL) {
    this.base = base;
  }

  /** Release audio hardware when a standalone viewer leaves the page. */
  dispose() {
    this.stopAll();
    if (this.clock) void this.clock.close();
    this.clock = undefined;
    this.loaded = null;
  }

  private loaded: AudioState | null = null;
  private loading: Promise<AudioState> | null = null;
  private volumeGain = 1;
  private banks = new Map<SampleInstrument, Bank>();
  private buffers = new LruCache<string, AudioBuffer>(
    256,
    CACHE_BYTES,
    (buffer) => buffer.numberOfChannels * buffer.length * Float32Array.BYTES_PER_ELEMENT,
  );
  private requests = new Map<string, Promise<AudioBuffer>>();
  private refresh: Promise<void> | null = null;
  private checkedAt = -Infinity;
  private voices = new Set<Voice>();
  private rotations: Rotations = new Map();
  // Lookahead visits attacks in score order without consuming sounding takes.
  private upcoming: Rotations = new Map();
  private generation = 0;
  private layeredPiano = false;

  /** Limit lookahead when a single piano attack can decode two long recordings. */
  get usesPianoLayers() {
    return this.layeredPiano;
  }

  /** Apply the score's volume to playback and auditions without touching the click. */
  setVolume(percent: number) {
    this.volumeGain = percent / 100;
    if (!this.loaded) return;
    const { master, context } = this.loaded;
    const gain = master.gain;
    const now = context.currentTime;
    const current = gain.value;
    gain.cancelScheduledValues(now);
    // Smooth live changes, but start the next note at the selected level when idle.
    if (this.voices.size && context.state === 'running') {
      gain.setValueAtTime(current, now);
      gain.linearRampToValueAtTime(this.volumeGain, now + 0.005);
    } else {
      gain.setValueAtTime(this.volumeGain, now);
    }
  }

  /** The desktop may have installed, disabled or removed a sound while away. */
  invalidateCatalog() {
    this.checkedAt = -Infinity;
  }

  /** Recheck installed revisions on playback and after a burst of auditions. */
  async load(
    instruments: readonly SampleInstrument[] = [],
    language?: UiLanguage,
    audition = false,
  ) {
    if (!this.loaded) {
      this.loading ??= this.loadCatalog().finally(() => {
        this.loading = null;
      });
      this.loaded = await this.loading;
      this.loaded.master.gain.value = this.volumeGain;
    } else if (this.base && instruments.some((id) => !this.loaded?.catalog.instruments[id])) {
      // Mobile can add verified sound banks while this edition stays open.
      const state = this.loaded;
      state.catalog = await soundCatalog(this.base);
    } else if (
      !this.base &&
      language &&
      instruments.some((id) => id !== 'piano') &&
      (!audition || performance.now() - this.checkedAt >= AUDITION_CATALOG_MS)
    ) {
      const state = this.loaded;
      this.refresh ??= soundCatalog()
        .then((catalog) => {
          for (const [id, bank] of this.banks) {
            const next = catalog.instruments[id];
            if (!next || next.unavailable || next.revision !== bank.revision) this.banks.delete(id);
          }
          state.catalog = catalog;
          this.checkedAt = performance.now();
        })
        .finally(() => {
          this.refresh = null;
        });
      await this.refresh;
    }
    const state = this.loaded;
    const unique = [...new Set(instruments)];
    const problems: Partial<Record<SampleInstrument, keyof typeof soundReasons>> = {};
    for (const id of unique) {
      const reason = state.catalog.instruments[id]?.unavailable;
      if (reason) problems[id] = reason;
    }
    const warning = soundWarning(language ?? 'en-US', problems);
    if (warning) {
      this.checkedAt = -Infinity;
      throw new Error(warning);
    }
    for (const id of unique) this.bank(state, id);
    if (!audition) {
      this.layeredPiano = unique.includes('piano') && !!this.banks.get('piano')?.pianoVelocities;
      this.buffers.setByteLimit(this.layeredPiano ? LAYERED_CACHE_BYTES : CACHE_BYTES);
    }
    return state;
  }

  /** Switch spaces without interrupting the dry signal or existing voices. */
  prepareReverb(preset?: Reverb) {
    this.loaded?.late.set(preset);
  }

  /** Prepare each upcoming attack once, including simultaneous and held notes. */
  async preload(attacks: readonly SampleRequest[]) {
    const state = this.loaded;
    if (!state) throw new Error('Audio catalog has not loaded');
    const files = new Set<string>();
    for (const { instrument, pitch, note, offset } of attacks) {
      const bank = this.bank(state, instrument);
      if (bank.oneShot && offset) continue;
      for (const { sample } of sampleLayers(bank, instrument, pitch, note, this.upcoming))
        files.add(this.url(state, bank, sample));
    }
    let cachedCount = 0;
    await Promise.all(
      [...files].map((url) => {
        if (this.buffers.has(url)) cachedCount++;
        return this.buffer(state, url);
      }),
    );
    return { count: files.size, cachedCount };
  }

  async resume() {
    const context = this.audioClock();
    if (context.state !== 'running') {
      try {
        await context.resume();
      } catch (error) {
        reportBrowserFailure('audio-context');
        throw error;
      }
    }
  }
  async suspend() {
    if (this.clock?.state === 'running') await this.clock.suspend();
  }
  now() {
    return this.clock?.currentTime ?? 0;
  }

  /** Resume gated samples at the given offset. Omit performance for a dry audition. */
  async play(
    pitches: readonly number[],
    start: number,
    duration: number,
    instrument: SampleInstrument,
    exactDuration = false,
    offset = 0,
    attack?: Attack,
    boundary?: number,
    performance?: Stage & { gain: number; endGain?: number },
  ) {
    const generation = this.generation;
    const state = this.loaded ?? (await this.load([instrument]));
    const bank = this.bank(state, instrument);
    if (generation !== this.generation) return;
    const oneShot = bank.oneShot ?? false;
    if (oneShot && offset > 0) return;
    const part = attack?.partId ?? '';
    const release = (bank.releaseMs ?? 350) / 1000;
    const piano = instrument === 'piano' ? performance : undefined;
    const balance =
      piano && Number.isFinite(piano.gain) && piano.gain > 0 && piano.gain <= 1 ? piano.gain : 1;

    const pan = performance?.pan ?? 0;
    const trim = 1 / Math.sqrt(1 + 0.25 * ((performance?.players ?? 1) - 1));
    const length = exactDuration ? duration : Math.max(0.05, duration);
    for (const pitch of pitches) {
      const tremolo = instrument === 'piano' ? attack?.tremolo : undefined;
      const layers = sampleLayers(bank, instrument, pitch, attack, this.rotations);
      // Decode both layers before touching the clock, even for an unprepared audition.
      const ready = await Promise.all(
        layers.map(async ({ sample, gain }) => ({
          sample,
          level: trim * MASTER_GAIN * bank.gain * gain * (tremolo?.gain ?? 1) * balance,
          buffer: await this.buffer(state, this.url(state, bank, sample), !!bank.pianoVelocities),
        })),
      );
      if (generation !== this.generation) return;
      // Loop boundaries must silence the entire previous pass, including its room return.
      const space =
        boundary !== undefined
          ? undefined
          : piano
            ? (state.pianoSpace ??= createPianoSpace(state.context, state.master))
            : performance?.players
              ? (state.room ??= createPianoSpace(state.context, state.master, false))
              : undefined;
      const when = Math.max(start, state.context.currentTime);
      for (const group of bank.chokeGroups ?? []) {
        if (group.triggers.includes(ready[0]!.sample.pitch)) this.choke(group, part, when);
      }
      for (const { sample, level, buffer } of ready) {
        const source = state.context.createBufferSource();
        const gain = state.context.createGain();
        source.buffer = buffer;
        source.playbackRate.value = 2 ** ((pitch - sample.pitch) / 12);
        const sampleOffset = (offset + (tremolo?.offsetSeconds ?? 0)) * source.playbackRate.value;
        if (sampleOffset >= buffer.duration) continue;
        // A seek into a resonant stroke resumes its fade at the elapsed level.
        const fade = Math.min(tremolo?.fadeSeconds ?? 0, offset + length);
        const endGain = performance?.endGain ?? 1;
        const releaseLevel = level * endGain;
        let ramp;
        if (endGain !== 1 && length > 0) {
          const progress = offset / (offset + length);
          ramp = { start: when, level: level + (releaseLevel - level) * progress };
          gain.gain.setValueAtTime(ramp.level, when);
          gain.gain.linearRampToValueAtTime(releaseLevel, when + length);
        } else if (offset < fade) {
          gain.gain.setValueAtTime(level * (offset / fade), when);
          gain.gain.linearRampToValueAtTime(level, when + (fade - offset));
        } else gain.gain.setValueAtTime(level, when);
        if (!oneShot) {
          if (endGain === 1) gain.gain.setValueAtTime(level, when + length);
          gain.gain.exponentialRampToValueAtTime(
            (0.001 * releaseLevel) / MASTER_GAIN,
            when + length + release,
          );
        }
        source.connect(gain);
        // Feed the existing voice envelope so stop, seek and release also
        // silence the resonant partial. No additional sample source is needed.
        const string = piano?.string;
        if (space && string && offset < string.time) {
          const mode = state.context.createBiquadFilter();
          mode.type = 'bandpass';
          mode.channelCountMode = 'explicit';
          mode.channelCount = 1;
          mode.frequency.value = string.hz;
          mode.Q.value = 36;
          const damping = state.context.createGain();
          damping.gain.setValueAtTime(0.065 * (1 - offset / string.time), when);
          damping.gain.linearRampToValueAtTime(0, when + string.time - offset);
          source.connect(mode).connect(damping).connect(gain);
        }
        const voice: Voice = { source, gain, when };
        for (const group of bank.chokeGroups ?? []) {
          if (group.targets.includes(sample.pitch)) {
            // Keep the choke independent of a gated sample's release envelope.
            voice.choke = { group, part, fade: state.context.createGain() };
          }
        }
        let output: AudioNode = gain;
        if (voice.choke) output = gain.connect(voice.choke.fade);
        if (boundary !== undefined) {
          const fade = state.context.createGain();
          output = output.connect(fade);
          voice.boundary = { fade, time: boundary };
          this.fadeBoundary(voice, when);
        }
        if (space) output.connect(space);
        if (pan) {
          output.channelCountMode = 'explicit';
          output.channelCount = 2;
          const panner = state.context.createStereoPanner();
          panner.pan.value = pan;
          output = output.connect(panner);
        }
        // Loop voices fade at the boundary, but the room decays across passes.
        if (performance) output.connect(state.late.input);
        output.connect(state.master);
        source.start(when, sampleOffset);
        if (!oneShot) {
          voice.envelope = { end: when + length, release, level: releaseLevel, ramp };
          voice.stopAt = when + length + release + 0.02;
          source.stop(voice.stopAt);
        }
        this.voices.add(voice);
        source.onended = () => {
          this.voices.delete(voice);
          source.disconnect();
          gain.disconnect();
          voice.choke?.fade.disconnect();
          voice.boundary?.fade.disconnect();
        };
      }
    }
  }

  private choke(group: ChokeGroup, part: string, when: number) {
    for (const voice of this.voices) {
      const target = voice.choke;
      if (!target || target.start !== undefined || target.group !== group || target.part !== part)
        continue;
      const end = when + group.fadeMs / 1000;
      target.fade.gain.setValueAtTime(1, when);
      target.fade.gain.linearRampToValueAtTime(0, end);
      // A later stop() replaces the previous one in Web Audio.
      if (voice.stopAt === undefined || end < voice.stopAt) voice.source.stop(end);
      target.start = when;
    }
  }

  // Cap both release tails and ungated percussion without cutting the waveform abruptly.
  private fadeBoundary(voice: Voice, now: number) {
    const { fade, time } = voice.boundary!;
    fade.gain.cancelScheduledValues(now);
    fade.gain.setValueAtTime(1, Math.max(now, time - 0.005));
    fade.gain.linearRampToValueAtTime(0, Math.max(now, time));
  }

  /** Keep sounding attacks at their original pitch and move only their release. */
  retime(now: number, ratio: number) {
    this.generation++;
    for (const voice of this.voices) {
      if (voice.when > now) {
        voice.source.stop();
        this.voices.delete(voice);
        continue;
      }
      if (voice.boundary && voice.boundary.time > now) {
        voice.boundary.time = now + (voice.boundary.time - now) * ratio;
        this.fadeBoundary(voice, now);
      }
      const choke = voice.choke;
      if (choke?.start !== undefined) {
        if (choke.start <= now) continue;
        // Undo the pending trigger's fade and stop before its attack is rescheduled.
        choke.fade.gain.cancelScheduledValues(now);
        choke.start = undefined;
        voice.source.stop(
          voice.stopAt ??
            voice.when + voice.source.buffer!.duration / voice.source.playbackRate.value,
        );
      }
      const envelope = voice.envelope;
      if (!envelope || envelope.end <= now) continue;
      const previousEnd = envelope.end;
      envelope.end = now + (previousEnd - now) * ratio;
      const { end, release, level } = envelope;
      const gain = voice.gain.gain;
      gain.cancelScheduledValues(now);
      const ramp = envelope.ramp;
      if (ramp) {
        // Anchor the interpolated level before replacing the rest of the ramp.
        ramp.level += (level - ramp.level) * ((now - ramp.start) / (previousEnd - ramp.start));
        ramp.start = now;
        gain.setValueAtTime(ramp.level, now);
        gain.linearRampToValueAtTime(level, end);
      } else gain.setValueAtTime(level, end);
      gain.exponentialRampToValueAtTime((0.001 * level) / MASTER_GAIN, end + release);
      voice.stopAt = end + release + 0.02;
      voice.source.stop(voice.stopAt);
    }
  }

  /** At natural completion let every scheduled release and one-shot finish. */
  stopAll(keepTails = false) {
    this.generation++;
    this.rotations.clear();
    this.upcoming.clear();
    if (keepTails) return;
    // A seek or stop must also discard samples already in the convolution kernel.
    this.loaded?.late.clear();
    if (this.loaded?.room) {
      this.loaded.room.disconnect();
      this.loaded.room = undefined;
    }
    if (this.loaded?.pianoSpace) {
      this.loaded.pianoSpace.disconnect();
      this.loaded.pianoSpace = undefined;
    }
    for (const voice of this.voices) {
      voice.source.stop();
      voice.source.disconnect();
      voice.gain.disconnect();
      voice.choke?.fade.disconnect();
      voice.boundary?.fade.disconnect();
      this.voices.delete(voice);
    }
  }

  private clock?: AudioContext;

  /** The metronome can run before any sample catalog is installed or loaded. */
  audioClock() {
    if (this.clock) return this.clock;
    let context: AudioContext;
    try {
      context = new (contextConstructor())();
    } catch (error) {
      reportBrowserFailure('audio-context');
      throw error;
    }
    this.clock = context;
    return context;
  }

  private async loadCatalog(): Promise<AudioState> {
    const context = this.audioClock();
    const master = context.createGain();
    master.connect(context.destination);
    const base = this.base ?? new URL(`${import.meta.env.BASE_URL}audio/`, window.location.href);
    try {
      const catalog = await soundCatalog(base);
      this.checkedAt = performance.now();
      const format = document.createElement('audio').canPlayType('audio/ogg; codecs="vorbis"')
        ? 'ogg'
        : 'mp3';
      return {
        context,
        master,
        late: new ReverbBus(master),
        catalog,
        base,
        format,
      } satisfies AudioState;
    } catch (error) {
      reportBrowserFailure('audio-catalog');
      master.disconnect();
      throw error;
    }
  }

  private bank(state: AudioState, instrument: SampleInstrument) {
    const cached = this.banks.get(instrument);
    if (cached) return cached;
    const entry = state.catalog.instruments[instrument];
    const gain = entry?.gain ?? 1;
    if (!Number.isFinite(gain) || gain <= 0) throw new Error(`invalid ${instrument} sample gain`);
    if (!entry || !Array.isArray(entry.samples) || !entry.samples.length)
      throw new Error(`invalid ${instrument} sample catalog`);
    if (entry.mapping !== undefined && entry.mapping !== 'nearest' && entry.mapping !== 'exact')
      throw new Error(`invalid ${instrument} sample mapping`);
    const bank = { ...entry, gain };
    this.banks.set(instrument, bank);
    return bank;
  }

  private url(state: AudioState, bank: Bank, sample: Sample) {
    const url = new URL(sample[state.format], state.base);
    if (bank.revision) url.searchParams.set('v', bank.revision);
    return url.href;
  }

  private buffer(state: AudioState, url: string, consumeLayer = false) {
    // Preload promotes the next recordings. Promoting a sounding pair again
    // can evict its successors before a wide run reaches them.
    const cached = consumeLayer ? this.buffers.peek(url) : this.buffers.get(url);
    if (cached) return Promise.resolve(cached);
    return cachedRequest(this.requests, url, async () => {
      const documentId = documentIdFromLocation();
      let decoding = false;
      let id: string | null = null;
      try {
        const response = await fetch(url);
        id = response.headers.get('X-Ossia-Request-Id');
        if (!response.ok) throw new Error(`audio sample ${url} failed to load`);
        const data = await response.arrayBuffer();
        decoding = true;
        const buffer = await state.context.decodeAudioData(data);
        this.buffers.set(url, buffer);
        return buffer;
      } catch (error) {
        this.checkedAt = -Infinity;
        reportBrowserFailure(decoding ? 'audio-decode' : 'audio-fetch', error, {
          format: state.format,
          documentId,
          requestId: id,
        });
        throw error;
      }
    });
  }
}

export const scoreAudio = new ScoreAudio();
