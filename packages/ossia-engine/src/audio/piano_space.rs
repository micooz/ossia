//! Stereo piano return. Keep the impulse response in sync with pianoSpace.ts.
use super::OUTPUT_RATE;
use std::f64::consts::TAU;

const RATE: f64 = OUTPUT_RATE as f64;
const LENGTH: usize = (OUTPUT_RATE as usize).div_ceil(8);
const CAPACITY: usize = LENGTH.next_power_of_two();
const MASK: usize = CAPACITY - 1;

struct Resonance {
    pole: [f64; 2],
    tail: [f64; 2],
    state: [f64; 2],
    gain: [f32; 2],
}

impl Resonance {
    fn new(hz: f64, decay_ms: f64, left: f64, right: f64) -> Self {
        let decay = decay_ms * RATE / 1000.;
        let phase = TAU * hz / RATE;
        let pole = |n: f64| {
            let r = (-n / decay).exp();
            let (sin, cos) = (phase * n).sin_cos();
            [cos * r, sin * r]
        };
        Self {
            pole: pole(1.),
            tail: pole(LENGTH as f64),
            state: [0.; 2],
            gain: [left, right].map(|g| (2. * g / decay) as f32),
        }
    }

    fn advance(&mut self, current: f32, expired: f32) -> f32 {
        // Complex rotation produces a damped sine without per-frame trig.
        // Subtract the expired input's contribution at the 125 ms boundary.
        let [x, y] = self.state;
        let [c, s] = self.pole;
        self.state = [
            c * x - s * y + f64::from(current) - self.tail[0] * f64::from(expired),
            s * x + c * y - self.tail[1] * f64::from(expired),
        ];
        self.state[1] as f32
    }
}

pub(super) struct PianoSpace {
    modes: [Resonance; 3],
    reflections: [[(usize, f32); 5]; 2],
    history: Vec<[f32; 3]>,
    cursor: usize,
}

impl PianoSpace {
    pub(super) fn new() -> Self {
        let reflections = [
            [
                (18.7, 0.056),
                (31.3, -0.042),
                (44.9, 0.032),
                (63.7, 0.022),
                (84.1, -0.013),
            ],
            [
                (23.9, 0.052),
                (29.1, 0.044),
                (49.7, -0.033),
                (58.3, 0.024),
                (78.7, -0.014),
            ],
        ]
        .map(|side| side.map(|(ms, level)| ((ms * RATE / 1000.).round() as usize, level)));
        Self {
            modes: [
                Resonance::new(97., 21., 0.092, 0.072),
                Resonance::new(173., 17., 0.056, 0.082),
                Resonance::new(317., 12., 0.066, 0.047),
            ],
            reflections,
            history: vec![[0.; 3]; CAPACITY],
            cursor: 0,
        }
    }

    pub(super) fn next(&mut self, input: f32, room: f32) -> [f32; 2] {
        let pos = self.cursor + CAPACITY;
        let expired = self.history[(pos - LENGTH) & MASK][0];
        // Soften the early reflections once, before the stereo taps.
        let filtered =
            (room + 2. * self.history[(pos - 1) & MASK][2] + self.history[(pos - 2) & MASK][2])
                * 0.25;
        self.history[self.cursor] = [input, filtered, room];
        self.cursor = (self.cursor + 1) & MASK;
        let mut out = [0.; 2];
        for mode in &mut self.modes {
            let response = mode.advance(input, expired);
            out[0] += response * mode.gain[0];
            out[1] += response * mode.gain[1];
        }
        for (channel, taps) in out.iter_mut().zip(&self.reflections) {
            for &(delay, gain) in taps {
                *channel += gain * self.history[(pos - delay) & MASK][1];
            }
        }
        out
    }
}

/// Constant-peak bandpass matching Web Audio's BiquadFilterNode. The
/// short fade damps the shared partial when its supporting key closes.
pub(super) struct StringMode {
    coeff: [f64; 3],
    state: [f64; 2],
    frames: f64,
}

impl StringMode {
    pub(super) fn new((hz, seconds): (f64, f64)) -> Self {
        let (sin, cos) = (TAU * hz / RATE).sin_cos();
        let alpha = sin / (2. * 36.);
        Self {
            coeff: [
                alpha / (1. + alpha),
                2. * cos / (1. + alpha),
                (alpha - 1.) / (1. + alpha),
            ],
            state: [0.; 2],
            frames: seconds * RATE,
        }
    }

    pub(super) fn next(&mut self, mono: f32, elapsed: usize) -> f32 {
        if elapsed as f64 >= self.frames {
            return 0.;
        }
        let [b, a1, a2] = self.coeff;
        let input = b * f64::from(mono);
        let y = input + self.state[0];
        self.state = [a1 * y + self.state[1], a2 * y - input];
        (0.065 * y * (1. - elapsed as f64 / self.frames)) as f32
    }
}

#[cfg(test)]
#[path = "../../tests/audio/piano_space.rs"]
mod tests;
