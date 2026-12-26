// Frequencies (Hz), decay time constants (ms) and stereo gains. Keep the
// impulse response aligned with the WAV mix in ossia-engine/src/audio.
const BODY_MODES = [
  [97, 21, 0.092, 0.072],
  [173, 17, 0.056, 0.082],
  [317, 12, 0.066, 0.047],
] as const;

// Early reflections use different paths to each ear. The short low-pass
// kernel softens reflected hammer attacks without filtering the dry signal.
const REFLECTIONS = [
  [
    [18.7, 0.056],
    [31.3, -0.042],
    [44.9, 0.032],
    [63.7, 0.022],
    [84.1, -0.013],
  ],
  [
    [23.9, 0.052],
    [29.1, 0.044],
    [49.7, -0.033],
    [58.3, 0.024],
    [78.7, -0.014],
  ],
] as const;

/** Generate the stereo wet impulse at the actual device's sample rate. */
export function pianoResponse(rate: number, body = true) {
  const frames = Math.ceil(rate * 0.125);
  const left = new Float32Array(frames);
  const right = new Float32Array(frames);
  for (const [hz, ms, l, r] of body ? BODY_MODES : []) {
    const decay = (rate * ms) / 1000;
    const phase = (2 * Math.PI * hz) / rate;
    // Normalize modal gain across sample rates and decay lengths.
    for (let i = 1; i < frames; i++) {
      const weight = (2 / decay) * Math.exp(-i / decay) * Math.sin(i * phase);
      left[i]! += weight * l;
      right[i]! += weight * r;
    }
  }
  for (const [channel, paths] of [
    [left, REFLECTIONS[0]],
    [right, REFLECTIONS[1]],
  ] as const) {
    for (const [ms, gain] of paths) {
      const i = Math.round((rate * ms) / 1000);
      channel[i]! += gain * 0.25;
      channel[i + 1]! += gain * 0.5;
      channel[i + 2]! += gain * 0.25;
    }
  }
  return [left, right] as const;
}

/** Feed one mono sum into a stereo return with the same reflections for all instruments. */
export function createPianoSpace(context: BaseAudioContext, master: GainNode, body = true) {
  const [left, right] = pianoResponse(context.sampleRate, body);
  const impulse = context.createBuffer(2, left.length, context.sampleRate);
  impulse.copyToChannel(left, 0);
  impulse.copyToChannel(right, 1);
  const space = context.createConvolver();
  space.channelCount = 1;
  space.channelCountMode = 'explicit';
  space.normalize = false;
  space.buffer = impulse;
  space.connect(master);
  return space;
}
