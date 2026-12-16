import type { PlaybackBeat } from '../../generated/protocol.ts';
import { loopCycle, loopPosition, type PlaybackLoop } from './playbackLoop.ts';

/** First pulse strictly after a position, including repeated performance measures. */
export function nextBeat(beats: PlaybackBeat[], position: number) {
  let low = 0;
  let high = beats.length;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (beats[mid]!.startSeconds <= position) low = mid + 1;
    else high = mid;
  }
  return low;
}

function sameMeter(a: PlaybackBeat, b: PlaybackBeat) {
  return a.count === b.count && a.denominator === b.denominator && a.dotted === b.dotted;
}

interface Pulse {
  time: number;
  beat: PlaybackBeat;
}

/** Schedule short clicks on the sample clock. Between playbacks, keep the local meter running. */
export class Metronome {
  private context: AudioContext;
  private timer?: number;
  private output: GainNode;
  private pending = new Map<OscillatorNode, Pulse & { visual: number; envelope: GainNode }>();
  private accents: number[];
  onPulse?: (index: number, accented: boolean, intervalMs: number) => void;
  private independent: boolean;
  private next: Pulse;
  private rate: number;
  private sync?: {
    beats: PlaybackBeat[];
    index: number;
    anchor: number;
    rate: number;
    start: number;
    loop?: PlaybackLoop | null;
    cycle: number;
  };

  constructor(
    context: AudioContext,
    beat: PlaybackBeat,
    rate: number | null,
    volume: number,
    accents: number[],
  ) {
    this.context = context;
    this.accents = accents;
    this.output = context.createGain();
    this.output.connect(context.destination);
    this.volume(volume);
    this.independent = rate === null;
    this.rate = rate ?? 1;
    this.next = { time: context.currentTime + 0.015, beat };
  }

  volume(value: number) {
    this.output.gain.value = value / 100;
  }

  follow(
    beats: PlaybackBeat[],
    anchor: number,
    rate: number,
    start: number,
    loop?: PlaybackLoop | null,
  ) {
    const now = this.context.currentTime;
    this.cancelFuture(now);
    if (this.independent) {
      this.sync = { beats, anchor, rate, start, loop, cycle: 0, index: 0 };
      this.schedule();
      return;
    }
    this.rate = rate;
    const position = Math.max(start, (now - anchor) * rate);
    const cycle = loop ? loopCycle(position, loop) : 0;
    const index = nextBeat(beats, loopPosition(position, loop) - 0.00001);
    this.sync = { beats, index, anchor, rate, start, loop, cycle };
    const pulse = this.linkedPulse();
    if (pulse) {
      this.next = pulse;
    } else {
      this.sync = undefined;
      const last = beats.at(-1)!;
      this.next = this.after({ beat: last, time: anchor + last.startSeconds / rate });
    }
    this.schedule();
  }

  /** Adopt a newly selected bar without disturbing the pulse within the same meter. */
  cue(beat: PlaybackBeat) {
    const current = this.next.beat;
    if (sameMeter(current, beat) && (this.independent || current.bpm === beat.bpm)) return;
    const now = this.context.currentTime;
    this.cancelFuture(now);
    this.sync = undefined;
    if (this.independent) this.adoptMeter(beat);
    else this.next = { time: now + 0.015, beat };
    this.schedule();
  }

  /** Keep the fractional pulse position as the player adjusts the independent BPM. */
  setTempo(beat: PlaybackBeat, rate: number | null) {
    const now = this.context.currentTime;
    this.cancelFuture(now);
    this.independent = rate === null;
    if (!this.independent) this.sync = undefined;
    const remaining = (this.next.time - now) * this.next.beat.bpm * this.rate;
    this.rate = rate ?? 1;
    this.next = {
      time: now + remaining / (beat.bpm * this.rate),
      beat: { ...beat, index: this.next.beat.index % beat.count },
    };
    this.schedule();
  }

  free(rate: number) {
    if (this.independent) rate = 1;
    const now = this.context.currentTime;
    this.cancelFuture(now);
    this.sync = undefined;
    this.next.time = now + ((this.next.time - now) * this.rate) / rate;
    this.rate = rate;
    this.schedule();
  }

  private cancelFuture(now: number) {
    window.clearTimeout(this.timer);
    for (const [node, pulse] of this.pending) {
      if (pulse.time <= now) continue;
      if (pulse.time < this.next.time) this.next = pulse;
      window.clearTimeout(pulse.visual);
      node.stop();
      this.pending.delete(node);
    }
  }

  private adoptMeter(meter: PlaybackBeat) {
    if (!sameMeter(this.next.beat, meter)) {
      this.next.beat = { ...meter, bpm: this.next.beat.bpm, index: 0 };
    }
  }

  private linkedPulse(): Pulse | undefined {
    const sync = this.sync!;
    const { beats, loop, anchor, rate } = sync;
    let beat = beats[sync.index];
    if (loop && (!beat || beat.startSeconds >= loop.end)) {
      sync.index = nextBeat(beats, loop.start - 0.00001);
      sync.cycle++;
      beat = beats[sync.index];
      if (!beat || beat.startSeconds >= loop.end) return;
    }
    if (!beat) return;
    const shift = loop ? sync.cycle * (loop.end - loop.start) : 0;
    return { beat, time: anchor + (beat.startSeconds + shift) / rate };
  }

  private after({ time, beat }: Pulse): Pulse {
    if (this.sync && !this.independent) {
      this.sync.index++;
      const next = this.linkedPulse();
      if (next) return next;
      this.sync = undefined;
    }
    return {
      // Bound the free-running queue even for extreme MIDI tempo events.
      time: time + Math.max(0.025, 60 / (beat.bpm * this.rate)),
      beat: { ...beat, index: (beat.index + 1) % beat.count },
    };
  }

  private schedule = () => {
    const now = this.context.currentTime;
    while (this.next.time <= now + 0.18) {
      // Manual clicks keep their own clock. Look up the meter at the scheduled
      // instant, not at the current playhead, which trails the lookahead window.
      if (this.independent && this.sync) {
        const { beats, anchor, rate, start } = this.sync;
        const position = loopPosition(
          Math.max(start, (this.next.time - anchor) * rate),
          this.sync.loop,
        );
        this.adoptMeter(beats[Math.max(0, nextBeat(beats, position + 1e-6) - 1)]!);
      }
      const pulse = this.next;
      this.next = this.after(pulse);
      if (pulse.time >= now - 0.01) this.click(pulse, (this.next.time - pulse.time) * 1000);
    }
    this.timer = window.setTimeout(this.schedule, 60);
  };

  /** Update upcoming clicks in place so editing an accent never resets the beat. */
  setAccents(accents: number[]) {
    this.accents = accents;
    for (const [node, pulse] of this.pending) {
      if (pulse.time <= this.context.currentTime) continue;
      node.frequency.cancelScheduledValues(pulse.time);
      pulse.envelope.gain.cancelScheduledValues(pulse.time);
      this.shapeClick(node, pulse.envelope, pulse);
    }
  }

  private shapeClick(node: OscillatorNode, envelope: GainNode, { time, beat }: Pulse) {
    const strong = this.accents.includes(beat.index);
    node.frequency.setValueAtTime(strong ? 1550 : 1060, time);
    node.frequency.exponentialRampToValueAtTime(strong ? 1050 : 740, time + 0.025);
    envelope.gain.setValueAtTime(0, time);
    envelope.gain.linearRampToValueAtTime(strong ? 0.48 : 0.32, time + 0.001);
    envelope.gain.exponentialRampToValueAtTime(0.0001, time + 0.055);
  }

  private click(pulse: Pulse, intervalMs: number) {
    const { time, beat } = pulse;
    const node = this.context.createOscillator();
    const envelope = this.context.createGain();
    this.shapeClick(node, envelope, pulse);
    node.connect(envelope).connect(this.output);
    const visual = window.setTimeout(
      () => this.onPulse?.(beat.index, this.accents.includes(beat.index), intervalMs),
      Math.max(0, time - this.context.currentTime) * 1000,
    );
    this.pending.set(node, { ...pulse, visual, envelope });
    node.onended = () => {
      this.pending.delete(node);
      node.disconnect();
      envelope.disconnect();
    };
    node.start(time);
    node.stop(time + 0.06);
  }

  stop() {
    window.clearTimeout(this.timer);
    this.output.disconnect();
    this.onPulse = undefined;
    for (const [node, pulse] of this.pending) {
      window.clearTimeout(pulse.visual);
      node.stop();
    }
    this.pending.clear();
  }
}
