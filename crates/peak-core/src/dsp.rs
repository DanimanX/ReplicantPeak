//! The synthesis engine.
//!
//! Peak-inspired architecture: three wavetable oscillators plus noise and ring
//! modulation, a resonant state-variable filter with a dedicated envelope, two
//! global LFOs and a serial FX chain. Eight voices by default.
//!
//! Everything the audio thread touches is preallocated: `process()` never
//! allocates, locks or blocks, and every recursive state is flushed against
//! denormals.

use crate::params::{ModDest, ModSlot, ModSource, Patch, MOD_SLOTS, P};
use crate::wavetable::Bank;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub enum Event {
    NoteOn { note: u8, velocity: f32 },
    NoteOff { note: u8 },
    AllNotesOff,
    PitchBend { normalized: f32 },
    ModWheel { value: f32 },
    Aftertouch { value: f32 },
}

const MAX_VOICES: usize = 16;
const DENORMAL_GUARD: f32 = 1.0e-20;

#[inline]
fn flush(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_clamp(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        0.0
    }
}

#[inline]
fn midi_to_hz(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// One-pole parameter smoother. Prevents zipper noise on knob drags.
#[derive(Clone, Copy)]
pub struct Smoothed {
    current: f32,
    target: f32,
    coeff: f32,
}

impl Smoothed {
    fn new(value: f32) -> Self {
        Self {
            current: value,
            target: value,
            coeff: 0.2,
        }
    }

    fn set_time(&mut self, seconds: f32, sample_rate: f32) {
        let n = (seconds * sample_rate).max(1.0);
        self.coeff = (1.0 - (-1.0 / n).exp()).clamp(0.0, 1.0);
    }

    fn set_target(&mut self, value: f32) {
        self.target = value;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.coeff;
        flush(self.current)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnvState {
    Idle,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
}

/// Peak's envelopes are AHDSR: attack, hold, decay, sustain and release.
pub struct Adsr {
    sample_rate: f32,
    attack: f32,
    hold: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    state: EnvState,
    level: f32,
    attack_inc: f32,
    hold_left: u32,
    decay_coef: f32,
    release_coef: f32,
}

impl Adsr {
    fn new(sample_rate: f32) -> Self {
        let mut env = Self {
            sample_rate,
            attack: 0.005,
            hold: 0.0,
            decay: 0.6,
            sustain: 0.8,
            release: 0.3,
            state: EnvState::Idle,
            level: 0.0,
            attack_inc: 1.0,
            hold_left: 0,
            decay_coef: 0.001,
            release_coef: 0.001,
        };
        env.set_times(0.005, 0.0, 0.6, 0.8, 0.3);
        env
    }

    fn set_times(&mut self, attack: f32, hold: f32, decay: f32, sustain: f32, release: f32) {
        if (self.attack - attack).abs() < 1e-6
            && (self.hold - hold).abs() < 1e-6
            && (self.decay - decay).abs() < 1e-6
            && (self.sustain - sustain).abs() < 1e-6
            && (self.release - release).abs() < 1e-6
        {
            return;
        }
        self.attack = attack.max(0.0005);
        self.hold = hold.max(0.0);
        self.decay = decay.max(0.001);
        self.sustain = sustain.clamp(0.0, 1.0);
        self.release = release.max(0.001);

        self.attack_inc = 1.0 / (self.attack * self.sample_rate).max(1.0);
        self.hold_left = (self.hold * self.sample_rate).round() as u32;
        // Reach ~99% of the target within the stated time.
        self.decay_coef = 1.0 - (-4.6 / (self.decay * self.sample_rate).max(1.0)).exp();
        self.release_coef = 1.0 - (-4.6 / (self.release * self.sample_rate).max(1.0)).exp();
    }

    fn gate_on(&mut self) {
        self.state = EnvState::Attack;
        self.hold_left = (self.hold * self.sample_rate).round() as u32;
    }

    fn gate_off(&mut self) {
        if self.state != EnvState::Idle {
            self.state = EnvState::Release;
        }
    }

    fn kill(&mut self) {
        self.state = EnvState::Idle;
        self.level = 0.0;
    }

    fn is_active(&self) -> bool {
        self.state != EnvState::Idle
    }

    #[inline]
    fn next(&mut self) -> f32 {
        match self.state {
            EnvState::Idle => self.level = 0.0,
            EnvState::Attack => {
                self.level += self.attack_inc;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.state = if self.hold_left > 0 {
                        EnvState::Hold
                    } else {
                        EnvState::Decay
                    };
                }
            }
            EnvState::Hold => {
                self.level = 1.0;
                if self.hold_left > 0 {
                    self.hold_left -= 1;
                }
                if self.hold_left == 0 {
                    self.state = EnvState::Decay;
                }
            }
            EnvState::Decay => {
                self.level += (self.sustain - self.level) * self.decay_coef;
                if (self.level - self.sustain).abs() < 1e-4 {
                    self.level = self.sustain;
                    self.state = EnvState::Sustain;
                }
            }
            EnvState::Sustain => self.level = self.sustain,
            EnvState::Release => {
                self.level -= self.level * self.release_coef;
                self.level = flush(self.level);
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.state = EnvState::Idle;
                }
            }
        }
        self.level
    }
}

/// Chris Huggett-inspired OTA multimode filter (Bass Station II / Peak architecture).
/// Provides 12 dB/oct (2-pole OTA state variable) and 24 dB/oct (4-pole cascaded OTA ladder
/// with non-linear saturation and authentic self-oscillation into a warm sine wave).
#[inline]
pub fn ota_sat(x: f32) -> f32 {
    x / (1.0 + 0.33 * x.abs())
}

#[inline]
pub fn analog_diode_sat(x: f32, drive: f32) -> f32 {
    let xin = x * drive;
    // Monotonic asymmetric transfer curve generating even harmonics (2nd and 4th)
    // with different positive/negative diode saturation thresholds without rectification.
    if xin >= 0.0 {
        xin / (1.0 + 0.75 * xin)
    } else {
        xin / (1.0 - 1.25 * xin)
    }
}

#[inline]
pub fn polyblep(t: f64, dt: f64) -> f32 {
    if t < dt {
        let d = t / dt;
        (2.0 * d - d * d - 1.0) as f32
    } else if t > 1.0 - dt {
        let d = (t - 1.0) / dt;
        (d * d + 2.0 * d + 1.0) as f32
    } else {
        0.0
    }
}

/// One-pole lowpass filter for analog smoothing in the distortion stage.
#[derive(Clone, Copy)]
pub struct OnePoleLp {
    z: f32,
    coeff: f32,
}

impl OnePoleLp {
    pub fn new(cutoff_hz: f32, sample_rate: f32) -> Self {
        let coeff =
            (1.0 - (-std::f32::consts::TAU * cutoff_hz / sample_rate).exp()).clamp(0.0, 1.0);
        Self { z: 0.0, coeff }
    }

    #[inline]
    pub fn tick(&mut self, input: f32) -> f32 {
        self.z += (input - self.z) * self.coeff;
        flush(self.z)
    }

    pub fn reset(&mut self) {
        self.z = 0.0;
    }
}

/// AC-coupling DC blocker emulating physical hardware output capacitors.
#[derive(Clone, Copy, Default)]
pub struct DcBlocker {
    x_prev: f32,
    y_prev: f32,
}

impl DcBlocker {
    #[inline]
    pub fn tick(&mut self, input: f32) -> f32 {
        let y = input - self.x_prev + 0.9985 * self.y_prev;
        self.x_prev = input;
        self.y_prev = flush(y);
        self.y_prev
    }

    pub fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }
}

/// 4-allpass polyphase IIR half-band 2x decimator (HIIR coefficients).
///
/// Flat passband to ~0.42·Fs with >60 dB alias rejection at minimal CPU cost,
/// zero allocations, and denormal-flushed state.
#[derive(Clone, Copy, Default)]
pub struct HalfBand2x {
    a1: f32,
    a2: f32,
    b1: f32,
    b2: f32,
    xa1: f32,
    xa2: f32,
    xb1: f32,
    xb2: f32,
}

impl HalfBand2x {
    const CA1: f32 = 0.077_115_08;
    const CA2: f32 = 0.506_064_7;
    const CB1: f32 = 0.265_968_53;
    const CB2: f32 = 0.779_658_46;

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    pub fn downsample(&mut self, s0: f32, s1: f32) -> f32 {
        // Even branch (2 cascaded 1st-order allpass sections on s0)
        let ya1 = Self::CA1 * (s0 - self.a1) + self.xa1;
        self.xa1 = s0;
        self.a1 = flush(ya1);
        let ya2 = Self::CA2 * (ya1 - self.a2) + self.xa2;
        self.xa2 = ya1;
        self.a2 = flush(ya2);

        // Odd branch (2 cascaded 1st-order allpass sections on s1)
        let yb1 = Self::CB1 * (s1 - self.b1) + self.xb1;
        self.xb1 = s1;
        self.b1 = flush(yb1);
        let yb2 = Self::CB2 * (yb1 - self.b2) + self.xb2;
        self.xb2 = yb1;
        self.b2 = flush(yb2);

        0.5 * (ya2 + yb2)
    }
}

#[derive(Clone, Copy, Default)]
pub struct OtaFilter {
    // 2-pole OTA SVF states
    ic1: f32,
    ic2: f32,
    // 4-pole cascaded OTA ladder states
    s0: f32,
    s1: f32,
    s2: f32,
    s3: f32,
}

impl OtaFilter {
    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
        self.s0 = 0.0;
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.s3 = 0.0;
    }

    #[inline]
    pub fn tick(
        &mut self,
        input: f32,
        cutoff_hz: f32,
        q: f32,
        mode: u8,
        poles: u8,
        sample_rate: f32,
    ) -> f32 {
        let nyquist = sample_rate * 0.49;
        let fc = cutoff_hz.clamp(12.0, nyquist);

        if poles == 1 {
            // 12 dB/oct: 2-pole OTA State Variable Filter
            let g = (std::f32::consts::PI * fc / sample_rate).tan();
            let damping = 2.0 - 1.95 * q.clamp(0.0, 0.999);
            let k = damping.max(0.02);
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;

            let v3 = input - self.ic2;
            let v1 = a1 * self.ic1 + a2 * v3;
            let v1_sat = ota_sat(v1 * 1.2) / 1.2;
            let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
            self.ic1 = 2.0 * v1_sat - self.ic1;
            self.ic2 = 2.0 * v2 - self.ic2;
            self.ic1 = flush(self.ic1);
            self.ic2 = flush(self.ic2);

            let low = v2;
            let band = v1;
            let high = input - k * v1 - v2;
            match mode {
                0 => low,
                1 => band,
                _ => high,
            }
        } else {
            // 24 dB/oct: 4-pole cascaded OTA ladder with gentle per-stage OTA
            // saturation, bass-drop compensation, and calibrated self-oscillation.
            let w = (std::f32::consts::PI * fc / sample_rate).min(1.48);
            let g = w.tan();
            let big_g = g / (1.0 + g);

            let q_clamped = q.clamp(0.0, 1.0);
            // Bass-drop compensation keeps low-end punch when resonance is raised.
            let input_comp = input * (1.0 + 0.55 * q_clamped);
            // Feedback reaches clean musical self-oscillation at q >= 0.95.
            let k = 4.45 * q_clamped;
            let fb = k * ota_sat(self.s3 * 1.4);
            let u = ota_sat(input_comp - fb);

            #[inline]
            fn stage_sat(x: f32) -> f32 {
                x / (1.0 + 0.08 * x.abs())
            }

            // Stage 0 (with gentle per-stage OTA saturation)
            let v0 = big_g * (u - self.s0);
            let y0 = stage_sat(v0 + self.s0);
            self.s0 = flush(y0 + v0);

            // Stage 1
            let v1 = big_g * (y0 - self.s1);
            let y1 = stage_sat(v1 + self.s1);
            self.s1 = flush(y1 + v1);

            // Stage 2
            let v2 = big_g * (y1 - self.s2);
            let y2 = stage_sat(v2 + self.s2);
            self.s2 = flush(y2 + v2);

            // Stage 3
            let v3 = big_g * (y2 - self.s3);
            let y3 = stage_sat(v3 + self.s3);
            self.s3 = flush(y3 + v3);

            match mode {
                0 => y3,
                1 => 3.0 * (y1 - y3),
                _ => u - 4.0 * y0 + 6.0 * y1 - 4.0 * y2 + y3,
            }
        }
    }
}

/// Peak's panel LFOs are per voice and free-running unless key sync is on.
/// `elapsed` implements the fade-in control, which the panel exposes as FADE.
struct Lfo {
    phase: f32,
    value: f32,
    sample_hold: f32,
    rng: u32,
    elapsed: f32,
}

impl Lfo {
    fn new(seed: u32) -> Self {
        Self {
            phase: 0.0,
            value: 0.0,
            sample_hold: 0.0,
            rng: seed | 1,
            elapsed: 0.0,
        }
    }

    #[inline]
    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// A new voice starts at a free-running phase, which is what Peak does with
    /// KeySync off (the default).
    fn retrigger(&mut self, seed: u32) {
        self.rng = seed | 1;
        self.phase = (seed >> 8) as f32 / (u32::MAX >> 8) as f32;
        self.sample_hold = self.random();
        self.elapsed = 0.0;
    }

    #[inline]
    fn advance(&mut self, rate: f32, shape: u8, sample_rate: f32, fade_s: f32) -> f32 {
        self.elapsed += 1.0 / sample_rate;
        self.phase += rate / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.sample_hold = self.random();
        }
        let p = self.phase;
        self.value = match shape {
            0 => (p * std::f32::consts::TAU).sin(),
            1 => {
                if p < 0.5 {
                    4.0 * p - 1.0
                } else {
                    3.0 - 4.0 * p
                }
            }
            2 => 2.0 * p - 1.0,
            3 => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => self.sample_hold,
        };
        if fade_s > 0.0005 {
            self.value *= (self.elapsed / fade_s).min(1.0);
        }
        self.value
    }
}

struct Voice {
    note: u8,
    velocity: f32,
    gate: bool,
    age: u64,
    phase: [f64; 3],
    vsync_phase: [f64; 3],
    aux_phase1: [f64; 3],
    aux_phase2: [f64; 3],
    prev_osc3: f32,
    freq: f32,
    target_freq: f32,
    unison_detune_ratio: f32,
    unison_pan: f32,
    unison_gain: f32,
    amp: Adsr,
    fenv: Adsr,
    mod_env2: Adsr,
    filter: OtaFilter,
    dc_block: DcBlocker,
    decimator: HalfBand2x,
    lfo1: Lfo,
    lfo2: Lfo,
    drift_phase: f32,
    /// Static per-oscillator tuning offset, Peak's Diverge control (-1..1).
    diverge: [f32; 3],
    filter_diverge: f32,
    noise_lp: f32,
    rng: u32,
    level: f32,
}

impl Voice {
    fn new(sample_rate: f32, seed: u32) -> Self {
        Self {
            note: 0,
            velocity: 0.0,
            gate: false,
            age: 0,
            phase: [0.0; 3],
            vsync_phase: [0.0; 3],
            aux_phase1: [0.0; 3],
            aux_phase2: [0.0; 3],
            prev_osc3: 0.0,
            freq: 0.0,
            target_freq: 0.0,
            unison_detune_ratio: 1.0,
            unison_pan: 0.5,
            unison_gain: 1.0,
            amp: Adsr::new(sample_rate),
            fenv: Adsr::new(sample_rate),
            mod_env2: Adsr::new(sample_rate),
            filter: OtaFilter::default(),
            dc_block: DcBlocker::default(),
            decimator: HalfBand2x::default(),
            lfo1: Lfo::new(seed ^ 0x9E37_79B9),
            lfo2: Lfo::new(seed ^ 0x85EB_CA6B),
            drift_phase: 0.0,
            diverge: [0.0; 3],
            filter_diverge: 0.0,
            noise_lp: 0.0,
            rng: seed | 1,
            level: 0.0,
        }
    }

    fn is_active(&self) -> bool {
        self.amp.is_active()
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        note: u8,
        velocity: f32,
        age: u64,
        glide_freq: Option<f32>,
        unison_detune_ratio: f32,
        unison_pan: f32,
        unison_gain: f32,
        legato: bool,
    ) {
        self.note = note;
        self.velocity = velocity;
        self.gate = true;
        self.age = age;
        self.unison_detune_ratio = unison_detune_ratio;
        self.unison_pan = unison_pan;
        self.unison_gain = unison_gain;
        self.target_freq = midi_to_hz(note as f32);
        match glide_freq {
            Some(f) => self.freq = f,
            None => self.freq = self.target_freq,
        }

        if legato && self.is_active() {
            return;
        }

        self.amp.gate_on();
        self.fenv.gate_on();
        self.mod_env2.gate_on();
        self.filter.reset();
        self.dc_block.reset();
        self.decimator.reset();
        self.noise_lp = 0.0;
        self.prev_osc3 = 0.0;

        // Peak's NCOs free-run by default: notes do not all start at phase 0.
        let mut phases = [0.0f64; 3];
        let mut aux1 = [0.0f64; 3];
        let mut aux2 = [0.0f64; 3];
        for o in 0..3 {
            phases[o] = self.next_unit() as f64;
            aux1[o] = self.next_unit() as f64;
            aux2[o] = self.next_unit() as f64;
        }
        self.phase = phases;
        self.vsync_phase = phases;
        self.aux_phase1 = aux1;
        self.aux_phase2 = aux2;
        self.drift_phase = self.next_unit();
        let mut diverge = [0.0f32; 3];
        for d in &mut diverge {
            *d = self.next_unit() * 2.0 - 1.0;
        }
        self.diverge = diverge;
        self.filter_diverge = self.next_unit() * 2.0 - 1.0;
        let seed = self.next_u32();
        self.lfo1.retrigger(seed);
        self.lfo2.retrigger(seed.rotate_left(11));
        self.level = 0.0;
    }

    fn release(&mut self) {
        self.gate = false;
        self.amp.gate_off();
        self.fenv.gate_off();
        self.mod_env2.gate_off();
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        // xorshift32: cheap, good enough for a noise source.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    #[inline]
    fn next_unit(&mut self) -> f32 {
        (self.next_u32() as f32 / u32::MAX as f32).clamp(0.0, 1.0)
    }

    #[inline]
    fn noise(&mut self, coeff: f32) -> f32 {
        let raw = self.next_unit() * 2.0 - 1.0;
        self.noise_lp += (raw - self.noise_lp) * coeff;
        self.noise_lp
    }
}

/// Simple circular delay buffer used by the Dattorro plate/hall reverb.
struct DelayBuf {
    buf: Vec<f32>,
    pos: usize,
}

impl DelayBuf {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn push(&mut self, x: f32) {
        self.buf[self.pos] = flush(x);
        self.pos = (self.pos + 1) % self.buf.len();
    }

    #[inline]
    fn tap(&self, delay_samples: usize) -> f32 {
        let len = self.buf.len();
        let d = delay_samples.clamp(1, len - 1);
        let idx = (self.pos + len - d) % len;
        self.buf[idx]
    }

    #[inline]
    fn tap_frac(&self, delay_samples: f32) -> f32 {
        let len = self.buf.len();
        let d = delay_samples.clamp(1.0, (len - 2) as f32);
        let mut p = self.pos as f32 - d;
        while p < 0.0 {
            p += len as f32;
        }
        let i0 = (p as usize) % len;
        let i1 = (i0 + 1) % len;
        let frac = p - p.floor();
        self.buf[i0] + (self.buf[i1] - self.buf[i0]) * frac
    }

    #[inline]
    fn allpass(&mut self, input: f32, delay_samples: usize, gain: f32) -> f32 {
        let delayed = self.tap(delay_samples);
        let vn = input - delayed * gain;
        self.push(vn);
        flush(delayed + vn * gain)
    }

    #[inline]
    fn allpass_mod(&mut self, input: f32, delay_samples: f32, gain: f32) -> f32 {
        let delayed = self.tap_frac(delay_samples);
        let vn = input - delayed * gain;
        self.push(vn);
        flush(delayed + vn * gain)
    }
}

/// Everything the FX chain needs, preallocated for the sample rate.
///
/// Includes a multi-tap BBD/Ensemble chorus, stereo ratio tape delay with
/// smooth slewing, and a modulated Jon Dattorro figure-8 plate/hall reverb.
struct Fx {
    sample_rate: f32,
    // Chorus (2-Tap, 4-Tap, Ensemble)
    chorus: [Vec<f32>; 2],
    chorus_pos: usize,
    chorus_phase: f32,
    chorus_fast_phase: f32,
    chorus_lp: [f32; 2],
    // Stereo Ratio Tape Delay
    delay: [Vec<f32>; 2],
    delay_pos: usize,
    delay_time_slew: f32,
    delay_lp: [f32; 2],
    delay_hp: [f32; 2],
    // Modulated Dattorro Plate/Hall Reverb
    rev_predelay: DelayBuf,
    rev_bw_lp: f32,
    rev_in_ap: [DelayBuf; 4],
    rev_in_ap_len: [usize; 4],
    rev_tank_ap1: [DelayBuf; 2],
    rev_tank_ap1_len: [f32; 2],
    rev_tank_d1: [DelayBuf; 2],
    rev_tank_d1_len: [usize; 2],
    rev_tank_ap2: [DelayBuf; 2],
    rev_tank_ap2_len: [usize; 2],
    rev_tank_d2: [DelayBuf; 2],
    rev_tank_d2_len: [usize; 2],
    rev_damp_lp: [f32; 2],
    rev_damp_hp: [f32; 2],
    rev_tank_out: [f32; 2],
    rev_lfo_phase: f32,
}

impl Fx {
    fn new(sample_rate: f32) -> Self {
        let chorus_len = ((sample_rate * 0.06) as usize).max(32);
        let max_delay = ((sample_rate * 2.2) as usize).max(32);
        // Scale classic Dattorro reference lengths (29761 Hz) to current sample rate.
        let s = sample_rate / 29_761.0;
        let sc = |n: f32| ((n * s).round() as usize).max(4);
        let in_ap_len = [sc(142.0), sc(107.0), sc(379.0), sc(277.0)];
        // Allocate enough headroom for "LARGE" (1.35x) + LFO excursion.
        let tank_ap1_len = [672.0 * s, 908.0 * s];
        let tank_d1_len = [sc(4453.0), sc(4217.0)];
        let tank_ap2_len = [sc(1800.0), sc(2656.0)];
        let tank_d2_len = [sc(3720.0), sc(3163.0)];
        let margin = sc(40.0) + 16;

        Self {
            sample_rate,
            chorus: [vec![0.0; chorus_len], vec![0.0; chorus_len]],
            chorus_pos: 0,
            chorus_phase: 0.0,
            chorus_fast_phase: 0.0,
            chorus_lp: [0.0; 2],
            delay: [vec![0.0; max_delay], vec![0.0; max_delay]],
            delay_pos: 0,
            delay_time_slew: 0.36,
            delay_lp: [0.0; 2],
            delay_hp: [0.0; 2],
            rev_predelay: DelayBuf::new(((sample_rate * 0.08) as usize).max(16)),
            rev_bw_lp: 0.0,
            rev_in_ap: [
                DelayBuf::new(in_ap_len[0] * 2 + 8),
                DelayBuf::new(in_ap_len[1] * 2 + 8),
                DelayBuf::new(in_ap_len[2] * 2 + 8),
                DelayBuf::new(in_ap_len[3] * 2 + 8),
            ],
            rev_in_ap_len: in_ap_len,
            rev_tank_ap1: [
                DelayBuf::new((tank_ap1_len[0] * 1.45) as usize + margin),
                DelayBuf::new((tank_ap1_len[1] * 1.45) as usize + margin),
            ],
            rev_tank_ap1_len: tank_ap1_len,
            rev_tank_d1: [
                DelayBuf::new((tank_d1_len[0] as f32 * 1.45) as usize + margin),
                DelayBuf::new((tank_d1_len[1] as f32 * 1.45) as usize + margin),
            ],
            rev_tank_d1_len: tank_d1_len,
            rev_tank_ap2: [
                DelayBuf::new((tank_ap2_len[0] as f32 * 1.45) as usize + margin),
                DelayBuf::new((tank_ap2_len[1] as f32 * 1.45) as usize + margin),
            ],
            rev_tank_ap2_len: tank_ap2_len,
            rev_tank_d2: [
                DelayBuf::new((tank_d2_len[0] as f32 * 1.45) as usize + margin),
                DelayBuf::new((tank_d2_len[1] as f32 * 1.45) as usize + margin),
            ],
            rev_tank_d2_len: tank_d2_len,
            rev_damp_lp: [0.0; 2],
            rev_damp_hp: [0.0; 2],
            rev_tank_out: [0.0; 2],
            rev_lfo_phase: 0.0,
        }
    }

    fn reset(&mut self) {
        for ch in 0..2 {
            self.chorus[ch].fill(0.0);
            self.delay[ch].fill(0.0);
        }
        self.chorus_lp = [0.0; 2];
        self.delay_lp = [0.0; 2];
        self.delay_hp = [0.0; 2];
        self.rev_predelay.reset();
        self.rev_bw_lp = 0.0;
        for ap in &mut self.rev_in_ap {
            ap.reset();
        }
        for i in 0..2 {
            self.rev_tank_ap1[i].reset();
            self.rev_tank_d1[i].reset();
            self.rev_tank_ap2[i].reset();
            self.rev_tank_d2[i].reset();
        }
        self.rev_damp_lp = [0.0; 2];
        self.rev_damp_hp = [0.0; 2];
        self.rev_tank_out = [0.0; 2];
    }

    #[inline]
    fn chorus_read(&self, channel: usize, delay_s: f32) -> f32 {
        let buf = &self.chorus[channel];
        let len = buf.len();
        let d = (delay_s * self.sample_rate).clamp(1.0, (len - 2) as f32);
        let mut p = self.chorus_pos as f32 - d;
        while p < 0.0 {
            p += len as f32;
        }
        let i0 = (p as usize) % len;
        let i1 = (i0 + 1) % len;
        let frac = p - p.floor();
        buf[i0] + (buf[i1] - buf[i0]) * frac
    }

    /// Multi-tap Peak chorus: 0 = 2-Tap, 1 = 4-Tap BBD, 2 = 3-phase String Ensemble.
    #[inline]
    fn process_chorus(&mut self, in_l: f32, in_r: f32, depth: f32, ch_type: u8) -> (f32, f32) {
        if depth <= 1e-4 {
            return (in_l, in_r);
        }
        self.chorus_phase += 0.34 / self.sample_rate;
        if self.chorus_phase >= 1.0 {
            self.chorus_phase -= 1.0;
        }
        self.chorus_fast_phase += 5.4 / self.sample_rate;
        if self.chorus_fast_phase >= 1.0 {
            self.chorus_fast_phase -= 1.0;
        }

        let pos = self.chorus_pos;
        self.chorus[0][pos] = in_l;
        self.chorus[1][pos] = in_r;

        let p = self.chorus_phase * std::f32::consts::TAU;
        let pf = self.chorus_fast_phase * std::f32::consts::TAU;
        let (wet_l, wet_r) = match ch_type {
            0 => {
                // 2-Tap quadrature BBD chorus
                let wl = self.chorus_read(0, 0.011 + 0.0038 * p.sin());
                let wr = self.chorus_read(1, 0.011 + 0.0038 * p.cos());
                (wl, wr)
            }
            2 => {
                // 3-phase vintage String Ensemble (0 / 120 / 240 deg, slow + fast shimmer)
                let a0 = 0.009 + 0.0032 * p.sin() + 0.00055 * pf.sin();
                let a1 =
                    0.012 + 0.0032 * (p + 2.094_395_2).sin() + 0.00055 * (pf + 2.094_395_2).sin();
                let a2 =
                    0.015 + 0.0032 * (p + 4.188_790_3).sin() + 0.00055 * (pf + 4.188_790_3).sin();
                let t0 = self.chorus_read(0, a0);
                let t1 = 0.5 * (self.chorus_read(0, a1) + self.chorus_read(1, a1));
                let t2 = self.chorus_read(1, a2);
                (
                    (t0 + 0.7 * t1 + 0.3 * t2) * 0.55,
                    (t2 + 0.7 * t1 + 0.3 * t0) * 0.55,
                )
            }
            _ => {
                // 4-Tap Peak default chorus
                let l1 = self.chorus_read(0, 0.0085 + 0.0032 * p.sin());
                let l2 =
                    self.chorus_read(1, 0.0155 + 0.0036 * (p + std::f32::consts::FRAC_PI_2).sin());
                let r1 = self.chorus_read(1, 0.0092 + 0.0032 * (p + std::f32::consts::PI).sin());
                let r2 = self.chorus_read(
                    0,
                    0.0162 + 0.0036 * (p + 3.0 * std::f32::consts::FRAC_PI_2).sin(),
                );
                (0.55 * l1 + 0.45 * l2, 0.55 * r1 + 0.45 * r2)
            }
        };

        self.chorus_pos = (pos + 1) % self.chorus[0].len();
        // Warm analog BBD wet low-pass (~7.5 kHz)
        let lp =
            (1.0 - (-std::f32::consts::TAU * 7_500.0 / self.sample_rate).exp()).clamp(0.1, 1.0);
        self.chorus_lp[0] += (wet_l - self.chorus_lp[0]) * lp;
        self.chorus_lp[1] += (wet_r - self.chorus_lp[1]) * lp;

        (
            in_l + flush(self.chorus_lp[0]) * 0.55 * depth,
            in_r + flush(self.chorus_lp[1]) * 0.55 * depth,
        )
    }

    /// Stereo ratio tape delay with smooth time slewing, ping-pong ratios, and
    /// LP+HP feedback damping.
    #[inline]
    fn process_delay(
        &mut self,
        in_l: f32,
        in_r: f32,
        time_s: f32,
        feedback: f32,
        mix: f32,
        ratio_idx: u8,
    ) -> (f32, f32) {
        if mix <= 1e-4 && feedback <= 1e-4 {
            return (in_l, in_r);
        }
        // Smooth exponential slew prevents zipper clicks when moving DelayTime.
        let slew = (1.0 - (-1.0 / (0.04 * self.sample_rate)).exp()).clamp(0.0001, 1.0);
        self.delay_time_slew += (time_s.clamp(0.01, 1.45) - self.delay_time_slew) * slew;

        let (rl, rr, ping_pong) = match ratio_idx {
            0 => (1.0f32, 1.0f32, false), // 1/1
            1 => (1.0, 0.75, true),       // 3/4
            2 => (1.0, 0.666_67, true),   // 2/3
            3 => (1.0, 0.5, true),        // 1/2 ping-pong
            _ => (0.666_67, 1.0, true),   // 3/2
        };

        let len = self.delay[0].len();
        let read_ch = |buf: &[f32], pos: usize, dt: f32| -> f32 {
            let d = (dt * self.sample_rate).clamp(1.0, (len - 2) as f32);
            let mut p = pos as f32 - d;
            while p < 0.0 {
                p += len as f32;
            }
            let i0 = (p as usize) % len;
            let i1 = (i0 + 1) % len;
            let frac = p - p.floor();
            buf[i0] + (buf[i1] - buf[i0]) * frac
        };

        let dl = read_ch(&self.delay[0], self.delay_pos, self.delay_time_slew * rl);
        let dr = read_ch(&self.delay[1], self.delay_pos, self.delay_time_slew * rr);

        // Tape feedback damping: LP (~4.5 kHz) + gentle HP (~90 Hz)
        let lp = 0.35;
        let hp = 0.012;
        self.delay_lp[0] += (dl - self.delay_lp[0]) * lp;
        self.delay_lp[1] += (dr - self.delay_lp[1]) * lp;
        self.delay_hp[0] += (self.delay_lp[0] - self.delay_hp[0]) * hp;
        self.delay_hp[1] += (self.delay_lp[1] - self.delay_hp[1]) * hp;
        let fb_l = flush(self.delay_lp[0] - self.delay_hp[0]) * feedback;
        let fb_r = flush(self.delay_lp[1] - self.delay_hp[1]) * feedback;

        if ping_pong {
            self.delay[0][self.delay_pos] = flush(in_l + fb_r * 0.72 + fb_l * 0.28);
            self.delay[1][self.delay_pos] = flush(in_r + fb_l * 0.72 + fb_r * 0.28);
        } else {
            self.delay[0][self.delay_pos] = flush(in_l + fb_l);
            self.delay[1][self.delay_pos] = flush(in_r + fb_r);
        }
        self.delay_pos = (self.delay_pos + 1) % len;

        (in_l + dl * mix, in_r + dr * mix)
    }

    /// Lush modulated Jon Dattorro figure-8 plate/hall reverb.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn process_reverb(
        &mut self,
        in_l: f32,
        in_r: f32,
        size: f32,
        mix: f32,
        rev_type: u8,
        damp: f32,
        mod_depth: f32,
    ) -> (f32, f32) {
        if mix <= 1e-4 {
            return (in_l, in_r);
        }
        let scale = match rev_type {
            0 => 0.72f32, // SMALL
            2 => 1.32,    // LARGE
            _ => 1.0,     // MEDIUM
        };
        let predelay_ms = match rev_type {
            0 => 10.0,
            2 => 36.0,
            _ => 20.0,
        };
        let decay = (0.35 + 0.59 * size.clamp(0.0, 1.0)).clamp(0.25, 0.94);
        let hf_damp = (0.12 + 0.75 * damp.clamp(0.0, 1.0)).clamp(0.05, 0.92);

        // Mono-summed pre-delay + input bandwidth filter + 4 input diffusers
        let mono_in = 0.5 * (in_l + in_r);
        self.rev_predelay.push(mono_in);
        let pd_samples = ((predelay_ms * 0.001 * self.sample_rate) as usize).max(1);
        let pd = self.rev_predelay.tap(pd_samples);
        self.rev_bw_lp += (pd - self.rev_bw_lp) * 0.68;
        let mut x = flush(self.rev_bw_lp);

        let in_gains = [0.75f32, 0.75, 0.625, 0.625];
        for (i, &g) in in_gains.iter().enumerate() {
            let d = ((self.rev_in_ap_len[i] as f32 * scale) as usize).max(2);
            x = self.rev_in_ap[i].allpass(x, d, g);
        }

        // Slow sinusoidal modulation inside tank diffusers removes metallic ringing
        self.rev_lfo_phase += 0.48 / self.sample_rate;
        if self.rev_lfo_phase >= 1.0 {
            self.rev_lfo_phase -= 1.0;
        }
        let lfo_a = (self.rev_lfo_phase * std::f32::consts::TAU).sin();
        let lfo_b = (self.rev_lfo_phase * std::f32::consts::TAU).cos();
        let mod_excursion = (self.sample_rate / 29_761.0) * 12.0 * mod_depth.clamp(0.0, 1.0);

        let prev_a = self.rev_tank_out[0];
        let prev_b = self.rev_tank_out[1];
        let mut next_out = [0.0f32; 2];

        for (side, out) in next_out.iter_mut().enumerate() {
            let cross = if side == 0 { prev_b } else { prev_a };
            let lfo = if side == 0 { lfo_a } else { lfo_b };
            let mut s = x + decay * cross;

            // Modulated decay diffuser 1
            let ap1_d = self.rev_tank_ap1_len[side] * scale + lfo * mod_excursion;
            s = self.rev_tank_ap1[side].allpass_mod(s, ap1_d, 0.70);

            // Tank delay 1
            self.rev_tank_d1[side].push(s);
            let d1_len = ((self.rev_tank_d1_len[side] as f32 * scale) as usize).max(4);
            s = self.rev_tank_d1[side].tap(d1_len);

            // HF damping LP + gentle LF damping HP
            self.rev_damp_lp[side] += (s - self.rev_damp_lp[side]) * (1.0 - hf_damp);
            let damped = flush(self.rev_damp_lp[side]);
            self.rev_damp_hp[side] += (damped - self.rev_damp_hp[side]) * 0.004;
            s = flush((damped - self.rev_damp_hp[side]) * decay);

            // Decay diffuser 2
            let ap2_d = ((self.rev_tank_ap2_len[side] as f32 * scale) as usize).max(4);
            s = self.rev_tank_ap2[side].allpass(s, ap2_d, 0.50);

            // Tank delay 2
            self.rev_tank_d2[side].push(s);
            let d2_len = ((self.rev_tank_d2_len[side] as f32 * scale) as usize).max(4);
            *out = self.rev_tank_d2[side].tap(d2_len);
        }
        self.rev_tank_out = next_out;

        // Symmetric multi-tap stereo decorrelated readout from both tank halves
        let k = self.sample_rate / 29_761.0 * scale;
        let t = |n: f32| ((n * k) as usize).max(2);
        let wet_l = 0.24
            * (self.rev_tank_d1[1].tap(t(266.0)) + self.rev_tank_d1[1].tap(t(2974.0))
                - self.rev_tank_ap2[1].tap(t(1913.0))
                + self.rev_tank_d2[1].tap(t(1996.0))
                - self.rev_tank_d1[0].tap(t(1990.0))
                - self.rev_tank_ap2[0].tap(t(187.0))
                - self.rev_tank_d2[0].tap(t(1066.0)));
        let wet_r = 0.24
            * (self.rev_tank_d1[0].tap(t(353.0)) + self.rev_tank_d1[0].tap(t(3627.0))
                - self.rev_tank_ap2[0].tap(t(1228.0))
                + self.rev_tank_d2[0].tap(t(2673.0))
                - self.rev_tank_d1[1].tap(t(2111.0))
                - self.rev_tank_ap2[1].tap(t(335.0))
                - self.rev_tank_d2[1].tap(t(121.0)));

        (in_l + flush(wet_l) * mix, in_r + flush(wet_r) * mix)
    }
}

/// Per-block, precomputed voice settings, so the inner loop stays branch-light.
#[derive(Clone, Copy)]
struct Voicing {
    osc_level: [f32; 3],
    osc_wave: [usize; 3],
    /// Bipolar Peak SHAPE amount for each oscillator, -1..=1.
    osc_shape: [f32; 3],
    osc_vsync: [f32; 3],
    osc_saw_density: [f32; 3],
    saw_density_detune: f32,
    osc_ratio: [f32; 3],
    noise: f32,
    ring: f32,
    cutoff: f32,
    reso: f32,
    drive: f32,
    post_filter_dist: f32,
    env_amt: f32,
    keytrack: f32,
    filter_mode: u8,
    filter_poles: u8,
    osc3_filter_mod: f32,
    fm12: f32,
    fm23: f32,
    fm31: f32,
    drift: f32,
    diverge: f32,
    glide_time: f32,
    bend_semitones: f32,
    amp_vel_sens: f32,
    filter_vel_sens: f32,
    animate1: f32,
    animate2: f32,
    oversample_2x: bool,
    volume: f32,
}

pub struct Engine {
    sample_rate: f32,
    bank: Option<Arc<Bank>>,
    voices: Vec<Voice>,
    fx: Fx,
    lfo3: Lfo,
    lfo4: Lfo,
    age: u64,
    pitch_bend: f32,
    mod_wheel: f32,
    aftertouch: f32,
    bend_range: f32,
    peak: f32,
    /// Number of voices that produced sound in the last block, for the UI meter.
    active_voices: usize,
    /// Portamento time from the last block, seconds.
    glide_time: f32,
    /// Cached voice allocation settings from the current patch.
    voice_mode: u8,
    unison_voices: usize,
    unison_detune: f32,
    unison_spread: f32,
    polyphony: usize,
    /// Anti-zipper smoothing for the two controls that are audible per sample.
    cutoff_smooth: Smoothed,
    gain_smooth: Smoothed,
    dist_filter_l: OnePoleLp,
    dist_filter_r: OnePoleLp,
    dist_decim_l: HalfBand2x,
    dist_decim_r: HalfBand2x,
    dist_prev_l: f32,
    dist_prev_r: f32,
    dc_block_l: DcBlocker,
    dc_block_r: DcBlocker,
}

impl Engine {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut cutoff_smooth = Smoothed::new(6_400.0);
        cutoff_smooth.set_time(0.004, sr);
        let mut gain_smooth = Smoothed::new(0.5);
        gain_smooth.set_time(0.010, sr);
        let dist_filter_l = OnePoleLp::new(14_000.0, sr);
        let dist_filter_r = OnePoleLp::new(14_000.0, sr);
        Self {
            sample_rate: sr,
            bank: None,
            voices: (0..MAX_VOICES)
                .map(|i| Voice::new(sr, 0x1234_5678 ^ (i as u32).wrapping_mul(0x9E37_79B9)))
                .collect(),
            fx: Fx::new(sr),
            lfo3: Lfo::new(0xC2B2_AE35),
            lfo4: Lfo::new(0x27D4_EB2F),
            age: 0,
            pitch_bend: 0.0,
            mod_wheel: 0.0,
            aftertouch: 0.0,
            bend_range: 2.0,
            peak: 0.0,
            active_voices: 0,
            glide_time: 0.0,
            voice_mode: 0,
            unison_voices: 1,
            unison_detune: 0.2,
            unison_spread: 0.5,
            polyphony: 8,
            cutoff_smooth,
            gain_smooth,
            dist_filter_l,
            dist_filter_r,
            dist_decim_l: HalfBand2x::default(),
            dist_decim_r: HalfBand2x::default(),
            dist_prev_l: 0.0,
            dist_prev_r: 0.0,
            dc_block_l: DcBlocker::default(),
            dc_block_r: DcBlocker::default(),
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sample_rate.max(8_000.0);
        if (sr - self.sample_rate).abs() < 0.5 {
            return;
        }
        self.sample_rate = sr;
        for (i, v) in self.voices.iter_mut().enumerate() {
            *v = Voice::new(sr, 0x1234_5678 ^ (i as u32).wrapping_mul(0x9E37_79B9));
        }
        self.fx = Fx::new(sr);
        self.dist_filter_l = OnePoleLp::new(14_000.0, sr);
        self.dist_filter_r = OnePoleLp::new(14_000.0, sr);
        self.dist_decim_l.reset();
        self.dist_decim_r.reset();
        self.dist_prev_l = 0.0;
        self.dist_prev_r = 0.0;
        self.dc_block_l = DcBlocker::default();
        self.dc_block_r = DcBlocker::default();
        self.peak = 0.0;
    }

    /// Install the bank derived from a validated firmware image.
    pub fn set_bank(&mut self, bank: Arc<Bank>) {
        self.bank = Some(bank);
        self.reset();
    }

    pub fn has_bank(&self) -> bool {
        self.bank.is_some()
    }

    pub fn bank(&self) -> Option<&Arc<Bank>> {
        self.bank.as_ref()
    }

    pub fn reset(&mut self) {
        for v in self.voices.iter_mut() {
            v.amp.kill();
            v.fenv.kill();
            v.mod_env2.kill();
            v.gate = false;
            v.filter.reset();
            v.dc_block.reset();
            v.decimator.reset();
        }
        self.fx.reset();
        self.dist_filter_l.reset();
        self.dist_filter_r.reset();
        self.dist_decim_l.reset();
        self.dist_decim_r.reset();
        self.dist_prev_l = 0.0;
        self.dist_prev_r = 0.0;
        self.dc_block_l.reset();
        self.dc_block_r.reset();
        self.peak = 0.0;
        self.gain_smooth.snap(0.0);
    }

    pub fn peak(&self) -> f32 {
        self.peak
    }

    pub fn active_voices(&self) -> usize {
        self.active_voices
    }

    fn alloc_voice_slot(&self, max_poly: usize) -> usize {
        let limit = max_poly.clamp(1, MAX_VOICES);
        if let Some(i) = self.voices[..limit].iter().position(|v| !v.is_active()) {
            return i;
        }
        let released = self.voices[..limit]
            .iter()
            .filter(|v| !v.gate)
            .min_by_key(|v| v.age)
            .map(|v| v.age);
        match released {
            Some(age) => self.voices[..limit]
                .iter()
                .position(|v| !v.gate && v.age == age)
                .unwrap_or(0),
            None => self.voices[..limit]
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| v.age)
                .map(|(i, _)| i)
                .unwrap_or(0),
        }
    }

    fn note_on(&mut self, note: u8, velocity: f32) {
        let patch_glide = self.glide_time;
        let is_mono = self.voice_mode == 2 || self.voice_mode == 3;
        let is_legato = self.voice_mode == 3;
        let max_poly = self.polyphony.clamp(1, MAX_VOICES);
        let u_count = self.unison_voices.clamp(1, max_poly);
        let u_gain = 1.0 / (u_count as f32).sqrt();

        if is_mono {
            let held_before = self.voices[..u_count]
                .iter()
                .any(|v| v.gate && v.is_active());
            let prev_freq = self.voices[0].freq;
            // Silence extra voices beyond unison count in mono mode.
            for v in self.voices[u_count..].iter_mut() {
                if v.is_active() {
                    v.release();
                }
            }
            for u in 0..u_count {
                let age = self.age;
                self.age = self.age.wrapping_add(1);
                let (detune_ratio, pan) =
                    unison_offsets(u, u_count, self.unison_detune, self.unison_spread, note);
                let glide = if patch_glide > 0.0005 && prev_freq > 0.0 {
                    Some(prev_freq)
                } else {
                    None
                };
                self.voices[u].start(
                    note,
                    velocity,
                    age,
                    glide,
                    detune_ratio,
                    pan,
                    u_gain,
                    is_legato && held_before,
                );
            }
            return;
        }

        // Poly / Poly 2 with optional Unison (u_count voices per note).
        if u_count == 1 {
            let age = self.age;
            self.age = self.age.wrapping_add(1);
            let (_, pan) = unison_offsets(0, 1, 0.0, 0.0, note);
            if let Some(v) = self.voices[..max_poly]
                .iter_mut()
                .find(|v| v.note == note && v.is_active())
            {
                let glide = if patch_glide > 0.0005 {
                    Some(v.freq)
                } else {
                    None
                };
                v.start(note, velocity, age, glide, 1.0, pan, 1.0, false);
                return;
            }
            let i = self.alloc_voice_slot(max_poly);
            let glide = if patch_glide > 0.0005 && self.voices[i].freq > 0.0 {
                Some(self.voices[i].freq)
            } else {
                None
            };
            self.voices[i].start(note, velocity, age, glide, 1.0, pan, 1.0, false);
        } else {
            // Release any existing unison group for the same note before re-allocating.
            for v in self.voices[..max_poly].iter_mut() {
                if v.note == note && v.gate {
                    v.gate = false;
                }
            }
            for u in 0..u_count {
                let age = self.age;
                self.age = self.age.wrapping_add(1);
                let i = self.alloc_voice_slot(max_poly);
                let (detune_ratio, pan) =
                    unison_offsets(u, u_count, self.unison_detune, self.unison_spread, note);
                let glide = if patch_glide > 0.0005 && self.voices[i].freq > 0.0 {
                    Some(self.voices[i].freq)
                } else {
                    None
                };
                self.voices[i].start(note, velocity, age, glide, detune_ratio, pan, u_gain, false);
            }
        }
    }

    fn note_off(&mut self, note: u8) {
        for v in self.voices.iter_mut() {
            if v.note == note && v.gate {
                v.release();
            }
        }
    }
}

#[inline]
fn unison_offsets(u: usize, count: usize, detune: f32, spread: f32, note: u8) -> (f32, f32) {
    if count <= 1 {
        let pan = if note % 2 == 0 { 0.47 } else { 0.53 };
        return (1.0, pan);
    }
    // Symmetric positions across -1..=1
    let pos = (2.0 * u as f32 / (count - 1) as f32) - 1.0;
    let cents = pos * detune.clamp(0.0, 1.0) * 45.0;
    let ratio = (cents / 1200.0).exp2();
    let pan = (0.5 + pos * spread.clamp(0.0, 1.0) * 0.48).clamp(0.02, 0.98);
    (ratio, pan)
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn eval_mod_source(
    src: ModSource,
    mod_wheel: f32,
    aftertouch: f32,
    velocity: f32,
    keyboard: f32,
    lfo1: f32,
    lfo2: f32,
    lfo3: f32,
    lfo4: f32,
    amp_env: f32,
    mod_env1: f32,
    mod_env2: f32,
    animate1: f32,
    animate2: f32,
    pitch_bend: f32,
    noise_val: f32,
) -> f32 {
    match src {
        ModSource::Direct => 1.0,
        ModSource::ModWheel => mod_wheel,
        ModSource::Aftertouch => aftertouch,
        ModSource::Velocity => velocity,
        ModSource::Keyboard => keyboard,
        ModSource::Lfo1Uni => (lfo1 + 1.0) * 0.5,
        ModSource::Lfo1Bi => lfo1,
        ModSource::Lfo2Uni => (lfo2 + 1.0) * 0.5,
        ModSource::Lfo2Bi => lfo2,
        ModSource::AmpEnv => amp_env,
        ModSource::ModEnv1 => mod_env1,
        ModSource::ModEnv2 => mod_env2,
        ModSource::Animate1 => animate1,
        ModSource::Animate2 => animate2,
        ModSource::Lfo3Uni => (lfo3 + 1.0) * 0.5,
        ModSource::Lfo3Bi => lfo3,
        ModSource::Lfo4Uni => (lfo4 + 1.0) * 0.5,
        ModSource::Lfo4Bi => lfo4,
        ModSource::BendUp => pitch_bend.max(0.0),
        ModSource::BendDown => (-pitch_bend).max(0.0),
        ModSource::Noise => noise_val,
    }
}

impl Engine {
    /// Render one stereo block. `left` and `right` must be the same length.
    ///
    /// Without a linked firmware the engine is silent by design: the gate is
    /// enforced here, not only in the UI.
    pub fn process(
        &mut self,
        patch: &Patch,
        events: &[Event],
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return;
        }

        let bank = match &self.bank {
            Some(b) => b.clone(),
            None => {
                left[..frames].iter_mut().for_each(|s| *s = 0.0);
                right[..frames].iter_mut().for_each(|s| *s = 0.0);
                self.peak = 0.0;
                self.active_voices = 0;
                return;
            }
        };

        self.glide_time = patch.get(P::Glide) / 1000.0;
        self.bend_range = patch.get(P::BendRange);
        self.voice_mode = patch.get(P::VoiceMode).round().clamp(0.0, 3.0) as u8;
        self.unison_voices = patch.get(P::UnisonVoices).round().clamp(1.0, 8.0) as usize;
        self.unison_detune = patch.get(P::UnisonDetune);
        self.unison_spread = patch.get(P::UnisonSpread);
        let poly = patch
            .get(P::Polyphony)
            .round()
            .clamp(1.0, MAX_VOICES as f32) as usize;
        self.polyphony = poly;

        for event in events {
            match *event {
                Event::NoteOn { note, velocity } => {
                    self.note_on(note, sanitize_clamp(velocity, 0.0, 1.0))
                }
                Event::NoteOff { note } => self.note_off(note),
                Event::AllNotesOff => {
                    for v in self.voices.iter_mut() {
                        v.release();
                    }
                }
                Event::PitchBend { normalized } => {
                    self.pitch_bend = sanitize_clamp(normalized, -1.0, 1.0);
                }
                Event::ModWheel { value } => {
                    self.mod_wheel = sanitize_clamp(value, 0.0, 1.0);
                }
                Event::Aftertouch { value } => {
                    self.aftertouch = sanitize_clamp(value, 0.0, 1.0);
                }
            }
        }

        self.voices.iter_mut().skip(poly).for_each(|v| {
            if v.is_active() {
                v.amp.kill();
                v.fenv.kill();
                v.mod_env2.kill();
                v.gate = false;
            }
        });

        let filter_type = patch.get(P::FilterType).round().clamp(0.0, 5.0) as u8;
        let (filter_mode, filter_poles) = match filter_type {
            0 => (0u8, 1u8), // LP 12
            1 => (0, 2),     // LP 24
            2 => (1, 1),     // BP 12
            3 => (2, 2),     // HP 24 (kept at index 3 for v1.0.0 presets)
            4 => (1, 2),     // BP 24
            _ => (2, 1),     // HP 12
        };

        let voicing = Voicing {
            osc_level: [
                patch.get(P::Osc1Level),
                patch.get(P::Osc2Level),
                patch.get(P::Osc3Level),
            ],
            osc_wave: [
                patch.get(P::Osc1Shape).round().clamp(0.0, 63.0) as usize,
                patch.get(P::Osc2Shape).round().clamp(0.0, 63.0) as usize,
                patch.get(P::Osc3Shape).round().clamp(0.0, 63.0) as usize,
            ],
            osc_shape: [
                patch.get(P::Osc1ShapeAmt),
                patch.get(P::Osc2ShapeAmt),
                patch.get(P::Osc3ShapeAmt),
            ],
            osc_vsync: [
                patch.get(P::Osc1Vsync),
                patch.get(P::Osc2Vsync),
                patch.get(P::Osc3Vsync),
            ],
            osc_saw_density: [
                patch.get(P::Osc1SawDensity),
                patch.get(P::Osc2SawDensity),
                patch.get(P::Osc3SawDensity),
            ],
            saw_density_detune: patch.get(P::SawDensityDetune),
            osc_ratio: [
                ((patch.get(P::Osc1Tune) + patch.get(P::Osc1Fine) / 100.0) / 12.0).exp2(),
                ((patch.get(P::Osc2Tune) + patch.get(P::Osc2Fine) / 100.0) / 12.0).exp2(),
                ((patch.get(P::Osc3Tune) + patch.get(P::Osc3Fine) / 100.0) / 12.0).exp2(),
            ],
            noise: patch.get(P::NoiseLevel),
            ring: patch.get(P::RingLevel),
            cutoff: patch.get(P::Cutoff),
            reso: patch.get(P::Reso),
            drive: patch.get(P::Drive),
            post_filter_dist: patch.get(P::PostFilterDist),
            env_amt: patch.get(P::FilterEnvAmt),
            keytrack: patch.get(P::Keytrack),
            filter_mode,
            filter_poles,
            osc3_filter_mod: patch.get(P::Osc3FilterMod),
            fm12: patch.get(P::Fm12),
            fm23: patch.get(P::Fm23),
            fm31: patch.get(P::Fm31),
            drift: patch.get(P::Drift),
            diverge: patch.get(P::Diverge),
            glide_time: self.glide_time,
            bend_semitones: self.pitch_bend * self.bend_range,
            amp_vel_sens: patch.get(P::AmpVelSens),
            filter_vel_sens: patch.get(P::FilterVelSens),
            animate1: patch.get(P::Animate1),
            animate2: patch.get(P::Animate2),
            oversample_2x: patch.get(P::Oversample).round() as u8 == 0,
            volume: patch.get(P::Volume),
        };

        // Pre-compact active modulation matrix slots once per block (zero alloc).
        let mut active_mods = [ModSlot::default(); MOD_SLOTS];
        let mut active_mod_count = 0usize;
        for &slot in &patch.mod_matrix {
            if slot.is_active() {
                active_mods[active_mod_count] = slot;
                active_mod_count += 1;
            }
        }
        let active_mods = &active_mods[..active_mod_count];

        let lfo1_rate = patch.get(P::Lfo1Rate);
        let lfo1_shape = patch.get(P::Lfo1Shape).round() as u8;
        let lfo1_depth = patch.get(P::Lfo1Depth);
        let lfo1_dest = patch.get(P::Lfo1Dest).round() as u8;
        let lfo1_fade = patch.get(P::Lfo1Fade) / 1000.0;
        let lfo2_rate = patch.get(P::Lfo2Rate);
        let lfo2_shape = patch.get(P::Lfo2Shape).round() as u8;
        let lfo2_depth = patch.get(P::Lfo2Depth);
        let lfo2_dest = patch.get(P::Lfo2Dest).round() as u8;
        let lfo2_fade = patch.get(P::Lfo2Fade) / 1000.0;
        let lfo3_rate = patch.get(P::Lfo3Rate);
        let lfo3_shape = patch.get(P::Lfo3Shape).round() as u8;
        let lfo4_rate = patch.get(P::Lfo4Rate);
        let lfo4_shape = patch.get(P::Lfo4Shape).round() as u8;

        let routes = [
            (0usize, lfo1_dest, lfo1_depth),
            (1usize, lfo2_dest, lfo2_depth),
        ];

        let amp_env = [
            patch.get(P::AmpAttack) / 1000.0,
            patch.get(P::AmpHold) / 1000.0,
            patch.get(P::AmpDecay) / 1000.0,
            patch.get(P::AmpSustain),
            patch.get(P::AmpRelease) / 1000.0,
        ];
        let filt_env = [
            patch.get(P::FilterAttack) / 1000.0,
            patch.get(P::FilterHold) / 1000.0,
            patch.get(P::FilterDecay) / 1000.0,
            patch.get(P::FilterSustain),
            patch.get(P::FilterRelease) / 1000.0,
        ];
        let mod2_env = [
            patch.get(P::ModEnv2Attack) / 1000.0,
            patch.get(P::ModEnv2Hold) / 1000.0,
            patch.get(P::ModEnv2Decay) / 1000.0,
            patch.get(P::ModEnv2Sustain),
            patch.get(P::ModEnv2Release) / 1000.0,
        ];
        for v in self.voices.iter_mut() {
            v.amp
                .set_times(amp_env[0], amp_env[1], amp_env[2], amp_env[3], amp_env[4]);
            v.fenv.set_times(
                filt_env[0],
                filt_env[1],
                filt_env[2],
                filt_env[3],
                filt_env[4],
            );
            v.mod_env2.set_times(
                mod2_env[0],
                mod2_env[1],
                mod2_env[2],
                mod2_env[3],
                mod2_env[4],
            );
        }

        let sr = self.sample_rate;
        let os_steps: usize = if voicing.oversample_2x { 2 } else { 1 };
        let os_sr = sr * os_steps as f32;
        let glide_coeff = if voicing.glide_time > 0.0005 {
            (1.0 - (-1.0 / (voicing.glide_time * sr)).exp()).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let master = 10.0f32.powf(voicing.volume / 20.0) * 0.25;
        self.cutoff_smooth.set_target(voicing.cutoff);
        self.gain_smooth.set_target(master);
        let chorus_mix = patch.get(P::Chorus);
        let chorus_type = patch.get(P::ChorusType).round().clamp(0.0, 2.0) as u8;
        let delay_time = patch.get(P::DelayTime) / 1000.0;
        let delay_fb = patch.get(P::DelayFeedback);
        let delay_mix = patch.get(P::DelayMix);
        let delay_ratio = patch.get(P::DelayRatio).round().clamp(0.0, 4.0) as u8;
        let reverb_size = patch.get(P::ReverbSize);
        let reverb_mix = patch.get(P::ReverbMix);
        let reverb_type = patch.get(P::ReverbType).round().clamp(0.0, 2.0) as u8;
        let reverb_damp = patch.get(P::ReverbDamp);
        let reverb_mod = patch.get(P::ReverbMod);
        let dist = patch.get(P::Dist);
        let dist_gain = 1.0 + dist * 12.0;
        let noise_cut = 80.0 * 250.0f32.powf(patch.get(P::NoiseTone).clamp(0.0, 1.0));
        let noise_coeff =
            (1.0 - (-std::f32::consts::TAU * noise_cut / os_sr).exp()).clamp(0.0005, 1.0);

        let mod_wheel = self.mod_wheel;
        let aftertouch = self.aftertouch;
        let pitch_bend = self.pitch_bend;

        let mut peak = 0.0f32;

        for i in 0..frames {
            let base_cutoff = self.cutoff_smooth.next();
            let lfo3 = self.lfo3.advance(lfo3_rate, lfo3_shape, sr, 0.0);
            let lfo4 = self.lfo4.advance(lfo4_rate, lfo4_shape, sr, 0.0);
            let mut mix_l = 0.0f32;
            let mut mix_r = 0.0f32;

            for v in self.voices.iter_mut() {
                if !v.is_active() {
                    continue;
                }
                if (v.freq - v.target_freq).abs() > 1e-3 {
                    v.freq += (v.target_freq - v.freq) * glide_coeff;
                }

                let amp_level = v.amp.next();
                let fenv_level = v.fenv.next();
                let mod2_level = v.mod_env2.next();
                if !v.is_active() {
                    continue;
                }

                // Per-voice LFO 1 & 2 (with optional mod-matrix rate offsets evaluated below)
                let lfo1 = v.lfo1.advance(lfo1_rate, lfo1_shape, sr, lfo1_fade);
                let lfo2 = v.lfo2.advance(lfo2_rate, lfo2_shape, sr, lfo2_fade);

                let mut pitch_mod = 0.0f32;
                let mut osc_pitch_mod = [0.0f32; 3];
                let mut osc_shape_mod = [0.0f32; 3];
                let mut osc_vsync_mod = [0.0f32; 3];
                let mut osc_lvl_mod = [0.0f32; 3];
                let mut cutoff_mod = 0.0f32;
                let mut reso_mod = 0.0f32;
                let mut drive_mod = 0.0f32;
                let mut post_dist_mod = 0.0f32;
                let mut amp_mod = 0.0f32;
                let mut noise_lvl_mod = 0.0f32;
                let mut ring_lvl_mod = 0.0f32;
                let mut fm12_mod = 0.0f32;
                let mut fm23_mod = 0.0f32;
                let mut fm31_mod = 0.0f32;
                let mut o3_filt_mod = 0.0f32;
                let mut ns_filt_mod = 0.0f32;
                let mut pan_mod = 0.0f32;

                for (index, dest, depth) in routes {
                    let value = (if index == 0 { lfo1 } else { lfo2 }) * depth;
                    match dest {
                        0 => pitch_mod += value,
                        1 => cutoff_mod += value,
                        2 => {
                            osc_shape_mod[0] += value;
                            osc_shape_mod[1] += value;
                            osc_shape_mod[2] += value;
                        }
                        _ => amp_mod += value,
                    }
                }

                // Evaluate active 16-slot modulation matrix entries
                if !active_mods.is_empty() {
                    let kbd = ((v.note as f32 - 60.0) / 48.0).clamp(-1.0, 1.0);
                    let noise_src = v.noise_lp;
                    for slot in active_mods {
                        let s1 = eval_mod_source(
                            slot.src1,
                            mod_wheel,
                            aftertouch,
                            v.velocity,
                            kbd,
                            lfo1,
                            lfo2,
                            lfo3,
                            lfo4,
                            amp_level,
                            fenv_level,
                            mod2_level,
                            voicing.animate1,
                            voicing.animate2,
                            pitch_bend,
                            noise_src,
                        );
                        let s2 = eval_mod_source(
                            slot.src2,
                            mod_wheel,
                            aftertouch,
                            v.velocity,
                            kbd,
                            lfo1,
                            lfo2,
                            lfo3,
                            lfo4,
                            amp_level,
                            fenv_level,
                            mod2_level,
                            voicing.animate1,
                            voicing.animate2,
                            pitch_bend,
                            noise_src,
                        );
                        let val = s1 * s2 * slot.depth;
                        match slot.dest {
                            ModDest::Osc123Pitch => pitch_mod += val,
                            ModDest::Osc1Pitch => osc_pitch_mod[0] += val,
                            ModDest::Osc2Pitch => osc_pitch_mod[1] += val,
                            ModDest::Osc3Pitch => osc_pitch_mod[2] += val,
                            ModDest::Osc1Vsync => osc_vsync_mod[0] += val,
                            ModDest::Osc2Vsync => osc_vsync_mod[1] += val,
                            ModDest::Osc3Vsync => osc_vsync_mod[2] += val,
                            ModDest::Osc1Shape => osc_shape_mod[0] += val,
                            ModDest::Osc2Shape => osc_shape_mod[1] += val,
                            ModDest::Osc3Shape => osc_shape_mod[2] += val,
                            ModDest::Osc123Shape => {
                                osc_shape_mod[0] += val;
                                osc_shape_mod[1] += val;
                                osc_shape_mod[2] += val;
                            }
                            ModDest::Osc1Level => osc_lvl_mod[0] += val,
                            ModDest::Osc2Level => osc_lvl_mod[1] += val,
                            ModDest::Osc3Level => osc_lvl_mod[2] += val,
                            ModDest::NoiseLevel => noise_lvl_mod += val,
                            ModDest::RingLevel => ring_lvl_mod += val,
                            ModDest::VcaLevel => amp_mod += val,
                            ModDest::FilterDrive => drive_mod += val,
                            ModDest::PostFilterDist => post_dist_mod += val,
                            ModDest::FilterCutoff => cutoff_mod += val * 2.5,
                            ModDest::FilterReso => reso_mod += val,
                            ModDest::Lfo1Rate | ModDest::Lfo2Rate => {}
                            ModDest::Fm12 => fm12_mod += val,
                            ModDest::Fm23 => fm23_mod += val,
                            ModDest::Fm31 => fm31_mod += val,
                            ModDest::Osc3FilterMod => o3_filt_mod += val,
                            ModDest::NoiseFilterMod => ns_filt_mod += val,
                            ModDest::Pan => pan_mod += val * 0.45,
                        }
                    }
                }

                let bend_ratio = (voicing.bend_semitones / 12.0 + pitch_mod).exp2();
                let base = v.freq * v.unison_detune_ratio * bend_ratio;
                let nyquist_os = os_sr * 0.45;

                // Slow analogue meander (Drift) + per-oscillator Diverge
                v.drift_phase += 0.09 / sr;
                if v.drift_phase >= 1.0 {
                    v.drift_phase -= 1.0;
                }
                let drift = (std::f32::consts::TAU * v.drift_phase).sin() * 0.62
                    + (std::f32::consts::TAU * v.drift_phase * 2.7).sin() * 0.38;
                let drift_ratio = (drift * voicing.drift * 12.0 / 1200.0).exp2();

                // Velocity sensitivity on filter envelope and amp
                let vel_flt_scale =
                    (1.0 + (v.velocity - 0.8) * voicing.filter_vel_sens).clamp(0.2, 2.0);
                let vel_amp = (1.0 - voicing.amp_vel_sens.abs() * 0.65)
                    + v.velocity * voicing.amp_vel_sens.abs() * 0.65;
                let vel_amp = if voicing.amp_vel_sens >= 0.0 {
                    // Preserve direct velocity response when AmpVelSens is positive
                    v.velocity.powf(0.5 + 0.5 * voicing.amp_vel_sens) * 0.5 + vel_amp * 0.5
                } else {
                    (1.0 - (1.0 - v.velocity) * voicing.amp_vel_sens).clamp(0.1, 1.5)
                };

                let eff_drive = (voicing.drive + drive_mod).clamp(0.0, 1.0);
                let drive_gain = 1.0 + eff_drive * 9.0;
                let drive_comp = 1.0 / (1.0 + eff_drive * 3.0);
                let eff_post_dist = (voicing.post_filter_dist + post_dist_mod).clamp(0.0, 1.0);
                let eff_reso = (voicing.reso + reso_mod).clamp(0.0, 1.0);
                let eff_fm12 = (voicing.fm12 + fm12_mod).clamp(0.0, 1.0);
                let eff_fm23 = (voicing.fm23 + fm23_mod).clamp(0.0, 1.0);
                let eff_fm31 = (voicing.fm31 + fm31_mod).clamp(0.0, 1.0);
                let eff_o3_filt = (voicing.osc3_filter_mod + o3_filt_mod).clamp(-1.0, 1.0);
                let eff_noise = (voicing.noise + noise_lvl_mod).clamp(0.0, 1.0);
                let eff_ring = (voicing.ring + ring_lvl_mod).clamp(0.0, 1.0);
                let eff_osc_lvl = [
                    (voicing.osc_level[0] + osc_lvl_mod[0]).clamp(0.0, 1.0),
                    (voicing.osc_level[1] + osc_lvl_mod[1]).clamp(0.0, 1.0),
                    (voicing.osc_level[2] + osc_lvl_mod[2]).clamp(0.0, 1.0),
                ];

                let key_offset = (v.note as f32 - 60.0) / 12.0 * voicing.keytrack;
                let env_octaves = voicing.env_amt * fenv_level * vel_flt_scale * 5.0;
                let lfo_octaves = cutoff_mod * 2.0;
                let diverge_offset = v.filter_diverge * voicing.diverge * 0.03;
                let base_voice_oct = key_offset + env_octaves + lfo_octaves + diverge_offset;

                // Oversampled non-linear voice core (2x HQ or 1x ECO).
                let mut os_out = [0.0f32; 2];
                for os_slot in os_out.iter_mut().take(os_steps) {
                    let mut osc = [0.0f32; 3];
                    for o in 0..3 {
                        let diverge_ratio = (v.diverge[o] * voicing.diverge * 8.0 / 1200.0).exp2();
                        let per_osc_pitch = if osc_pitch_mod[o].abs() > 1e-5 {
                            osc_pitch_mod[o].exp2()
                        } else {
                            1.0
                        };
                        let f = base
                            * voicing.osc_ratio[o]
                            * drift_ratio
                            * diverge_ratio
                            * per_osc_pitch;
                        if f >= nyquist_os {
                            continue;
                        }
                        let dt = (f / os_sr) as f64;
                        v.phase[o] += dt;
                        let wrapped = v.phase[o] >= 1.0;
                        if wrapped {
                            v.phase[o] -= 1.0;
                        }

                        // Peak Vsync: virtual slave oscillator hard-synced to master phase.
                        let vsync = (voicing.osc_vsync[o] + osc_vsync_mod[o]).clamp(0.0, 1.0);
                        let (base_phase, eff_dt) = if vsync > 1e-4 {
                            let sync_ratio = (vsync * 3.0).exp2() as f64;
                            let sync_dt = dt * sync_ratio;
                            if wrapped {
                                v.vsync_phase[o] = (v.phase[o] * sync_ratio).fract();
                            } else {
                                v.vsync_phase[o] = (v.vsync_phase[o] + sync_dt).fract();
                            }
                            (v.vsync_phase[o], sync_dt.min(0.45))
                        } else {
                            (v.phase[o], dt)
                        };

                        let shape = (voicing.osc_shape[o] + osc_shape_mod[o]).clamp(-1.0, 1.0);

                        // Peak FM triangle: O1>O2, O2>O3, O3>O1
                        let mut read_phase = base_phase;
                        if o == 0 && eff_fm31 > 1e-4 {
                            read_phase += (v.prev_osc3 * eff_fm31 * 0.75) as f64;
                        } else if o == 1 && eff_fm12 > 1e-4 {
                            read_phase += (osc[0] * eff_fm12 * 0.75) as f64;
                        } else if o == 2 && eff_fm23 > 1e-4 {
                            read_phase += (osc[1] * eff_fm23 * 0.75) as f64;
                        }
                        read_phase = read_phase.rem_euclid(1.0);

                        let wave_type = voicing.osc_wave[o];
                        osc[o] = match wave_type {
                            0 => {
                                let raw = (read_phase as f32 * std::f32::consts::TAU).sin();
                                if shape.abs() > 1e-4 {
                                    analog_diode_sat(raw, 1.0 + shape.abs() * 3.5)
                                } else {
                                    raw
                                }
                            }
                            1 => {
                                let p = read_phase as f32;
                                let raw = if p < 0.5 {
                                    4.0 * p - 1.0
                                } else {
                                    3.0 - 4.0 * p
                                };
                                if shape.abs() > 1e-4 {
                                    let folded = (raw
                                        * (1.0 + shape.abs() * 2.0)
                                        * std::f32::consts::FRAC_PI_2)
                                        .sin();
                                    analog_diode_sat(folded, 1.0 + shape.abs() * 1.5)
                                } else {
                                    raw
                                }
                            }
                            2 => {
                                let p = read_phase;
                                let saw_center = (2.0 * p - 1.0) as f32 - polyblep(p, eff_dt);
                                // Dedicated Peak Saw Density + Density Detune, with
                                // backwards-compatible fallback to positive SHAPE.
                                let dens = voicing.osc_saw_density[o];
                                let (cluster_amt, detune_cents) = if dens > 1e-4 {
                                    (dens, 5.0 + 45.0 * voicing.saw_density_detune)
                                } else if shape > 0.005 {
                                    (shape, 35.0 * shape)
                                } else {
                                    (0.0, 0.0)
                                };
                                if cluster_amt > 1e-4 {
                                    let ratio_side1 = (detune_cents / 1200.0).exp2() as f64;
                                    let ratio_side2 = (-detune_cents / 1200.0).exp2() as f64;
                                    let dt1 = eff_dt * ratio_side1;
                                    let dt2 = eff_dt * ratio_side2;

                                    v.aux_phase1[o] += dt1;
                                    if v.aux_phase1[o] >= 1.0 {
                                        v.aux_phase1[o] -= 1.0;
                                    }
                                    v.aux_phase2[o] += dt2;
                                    if v.aux_phase2[o] >= 1.0 {
                                        v.aux_phase2[o] -= 1.0;
                                    }

                                    let saw_side1 = (2.0 * v.aux_phase1[o] - 1.0) as f32
                                        - polyblep(v.aux_phase1[o], dt1);
                                    let saw_side2 = (2.0 * v.aux_phase2[o] - 1.0) as f32
                                        - polyblep(v.aux_phase2[o], dt2);

                                    let center_gain = 1.0 - 0.35 * cluster_amt;
                                    let side_gain = 0.5 * cluster_amt;
                                    (saw_center * center_gain + (saw_side1 + saw_side2) * side_gain)
                                        / (1.0 + 0.35 * cluster_amt)
                                } else if shape < -0.005 {
                                    let s = -shape;
                                    let dual = (4.0 * ((p * 2.0).fract()) - 2.0) as f32 * 0.5;
                                    saw_center * (1.0 - s * 0.6) + dual * (s * 0.6)
                                } else {
                                    saw_center
                                }
                            }
                            3 => {
                                let duty = (0.5 + 0.46 * shape).clamp(0.03, 0.97) as f64;
                                let naive = if read_phase < duty { 1.0_f32 } else { -1.0_f32 };
                                let blep1 = polyblep(read_phase, eff_dt);
                                let phase_d = (read_phase - duty).rem_euclid(1.0);
                                let blep2 = polyblep(phase_d, eff_dt);
                                naive + blep1 - blep2
                            }
                            _ => {
                                let level = Bank::level_for(os_sr, f);
                                bank.sample_shape(wave_type, shape, level, read_phase as f32)
                            }
                        };
                    }
                    v.prev_osc3 = osc[2];

                    let mut signal =
                        osc[0] * eff_osc_lvl[0] + osc[1] * eff_osc_lvl[1] + osc[2] * eff_osc_lvl[2];

                    if eff_ring > 1e-4 {
                        signal += osc[0] * osc[1] * eff_ring;
                    }
                    let noise_sample = if eff_noise > 1e-4 || ns_filt_mod.abs() > 1e-4 {
                        v.noise(noise_coeff)
                    } else {
                        0.0
                    };
                    if eff_noise > 1e-4 {
                        signal += noise_sample * eff_noise;
                    }

                    // Stage 1: Pre-filter analogue diode overdrive
                    let signal_driven = if eff_drive > 1e-4 {
                        analog_diode_sat(signal, drive_gain) * drive_comp
                    } else {
                        signal
                    };

                    let osc3_octaves = osc[2] * eff_o3_filt * 3.5;
                    let noise_octaves = noise_sample * ns_filt_mod * 2.5;
                    let cutoff = (base_cutoff
                        * (base_voice_oct + osc3_octaves + noise_octaves).exp2())
                    .clamp(15.0, nyquist_os);

                    let filtered = v.filter.tick(
                        signal_driven,
                        cutoff,
                        eff_reso,
                        voicing.filter_mode,
                        voicing.filter_poles,
                        os_sr,
                    );

                    // Stage 2: Dedicated per-voice Post-Filter analogue distortion
                    let post_driven = if eff_post_dist > 1e-4 {
                        let pg = 1.0 + eff_post_dist * 7.5;
                        analog_diode_sat(filtered, pg) / (1.0 + eff_post_dist * 1.4)
                    } else if eff_drive > 1e-4 {
                        // Subtle residual OTA warmth from pre-filter overdrive
                        analog_diode_sat(filtered, 1.0 + eff_drive * 1.2)
                    } else {
                        filtered
                    };

                    *os_slot = post_driven;
                }

                let voice_raw = if os_steps == 2 {
                    v.decimator.downsample(os_out[0], os_out[1])
                } else {
                    os_out[0]
                };
                // Per-voice AC coupling removes DC offset from asymmetric diode saturation.
                let voice_clean = v.dc_block.tick(voice_raw);

                let amp = amp_level * vel_amp * v.unison_gain * (1.0 + amp_mod).clamp(0.0, 2.0);
                let out = voice_clean * amp;
                let pan = (v.unison_pan + pan_mod).clamp(0.02, 0.98);
                mix_l += out * (1.0 - pan);
                mix_r += out * pan;
                v.level = out;
            }

            // Stage 3: Global Post-VCA Distortion (2x oversampled in HQ mode) + Stereo FX chain.
            let mut l = mix_l;
            let mut r = mix_r;
            if dist > 1e-4 {
                let comp = 1.0 / (1.0 + dist * 0.9);
                if voicing.oversample_2x {
                    let mid_l = 0.5 * (self.dist_prev_l + l);
                    let mid_r = 0.5 * (self.dist_prev_r + r);
                    self.dist_prev_l = l;
                    self.dist_prev_r = r;
                    let s0_l = analog_diode_sat(mid_l, dist_gain) * comp;
                    let s1_l = analog_diode_sat(l, dist_gain) * comp;
                    let s0_r = analog_diode_sat(mid_r, dist_gain) * comp;
                    let s1_r = analog_diode_sat(r, dist_gain) * comp;
                    l = self
                        .dist_filter_l
                        .tick(self.dist_decim_l.downsample(s0_l, s1_l));
                    r = self
                        .dist_filter_r
                        .tick(self.dist_decim_r.downsample(s0_r, s1_r));
                } else {
                    let sat_l = analog_diode_sat(l, dist_gain) * comp;
                    let sat_r = analog_diode_sat(r, dist_gain) * comp;
                    l = self.dist_filter_l.tick(sat_l);
                    r = self.dist_filter_r.tick(sat_r);
                }
            } else {
                self.dist_prev_l = l;
                self.dist_prev_r = r;
            }
            if chorus_mix > 1e-4 {
                (l, r) = self.fx.process_chorus(l, r, chorus_mix, chorus_type);
            }
            if delay_mix > 1e-4 || delay_fb > 1e-4 {
                (l, r) = self
                    .fx
                    .process_delay(l, r, delay_time, delay_fb, delay_mix, delay_ratio);
            }
            if reverb_mix > 1e-4 {
                (l, r) = self.fx.process_reverb(
                    l,
                    r,
                    reverb_size,
                    reverb_mix,
                    reverb_type,
                    reverb_damp,
                    reverb_mod,
                );
            }

            let l_dc = self.dc_block_l.tick(l);
            let r_dc = self.dc_block_r.tick(r);
            let gain = self.gain_smooth.next();
            let l = sanitize_clamp(l_dc * gain, -1.2, 1.2);
            let r = sanitize_clamp(r_dc * gain, -1.2, 1.2);
            left[i] = l;
            right[i] = r;
            peak = peak.max(l.abs()).max(r.abs());
        }

        // Any voice whose amp envelope died is free again.
        self.peak = peak;
        self.active_voices = self.voices.iter().filter(|v| v.is_active()).count();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Patch;
    use std::time::Instant;

    fn block(engine: &mut Engine, patch: &Patch, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let mut l = vec![0.0; frames];
        let mut r = vec![0.0; frames];
        engine.process(patch, &[], &mut l, &mut r);
        (l, r)
    }

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32).sqrt()
    }

    #[test]
    fn silent_without_firmware_bank() {
        let mut engine = Engine::new(48_000.0);
        let patch = Patch::default();
        engine.process(
            &patch,
            &[Event::NoteOn {
                note: 60,
                velocity: 1.0,
            }],
            &mut vec![0.0; 512],
            &mut vec![0.0; 512],
        );
        let (l, r) = block(&mut engine, &patch, 4096);
        assert_eq!(rms(&l), 0.0);
        assert_eq!(rms(&r), 0.0);
        assert!(!engine.has_bank());
    }

    #[test]
    fn note_on_produces_sound() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(1));
        let patch = Patch::default();
        engine.process(
            &patch,
            &[Event::NoteOn {
                note: 60,
                velocity: 1.0,
            }],
            &mut vec![0.0; 64],
            &mut vec![0.0; 64],
        );
        let (l, r) = block(&mut engine, &patch, 8192);
        assert!(rms(&l) > 0.01, "rms {}", rms(&l));
        assert!(rms(&r) > 0.01);
        assert!(engine.active_voices() >= 1);
    }

    #[test]
    fn note_off_releases_to_silence() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(1));
        let mut patch = Patch::default();
        patch.set(P::AmpRelease, 30.0);
        for fx in [
            P::ReverbMix,
            P::DelayMix,
            P::Chorus,
            P::Dist,
            P::DelayFeedback,
        ] {
            patch.set(fx, 0.0);
        }
        engine.process(
            &patch,
            &[Event::NoteOn {
                note: 60,
                velocity: 1.0,
            }],
            &mut vec![0.0; 64],
            &mut vec![0.0; 64],
        );
        let _ = block(&mut engine, &patch, 4096);
        engine.process(
            &patch,
            &[Event::NoteOff { note: 60 }],
            &mut vec![0.0; 64],
            &mut vec![0.0; 64],
        );
        let (l, _) = block(&mut engine, &patch, 24_000);
        let tail = &l[l.len() - 2048..];
        assert!(rms(tail) < 1e-5, "tail rms {}", rms(tail));
        assert_eq!(engine.active_voices(), 0);
    }

    #[test]
    fn polyphony_limit_is_enforced() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(1));
        let mut patch = Patch::default();
        patch.set(P::Polyphony, 2.0);
        for note in 60..68 {
            engine.process(
                &patch,
                &[Event::NoteOn {
                    note,
                    velocity: 1.0,
                }],
                &mut [0.0; 32],
                &mut [0.0; 32],
            );
        }
        let _ = block(&mut engine, &patch, 2048);
        assert!(engine.active_voices() <= 2, "{}", engine.active_voices());
    }

    #[test]
    fn peakdist03_presets_render_finite_distorted_audio() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(crate::wavetable::Bank::generate(42));
        for syx in crate::preset::PEAK_DIST_03_SYX_ALL {
            let (name, patch) = crate::preset::parse_syx_patch(syx).expect("syx parse");
            let mut l = vec![0.0; 1024];
            let mut r = vec![0.0; 1024];
            engine.process(
                &patch,
                &[Event::NoteOn {
                    note: 60,
                    velocity: 0.9,
                }],
                &mut l,
                &mut r,
            );
            let energy = rms(&l) + rms(&r);
            assert!(
                energy > 0.001,
                "{}: expected audio output, got rms {}",
                name,
                energy
            );
            for s in l.iter().chain(r.iter()) {
                assert!(s.is_finite(), "{}: sample is not finite", name);
            }
        }
    }

    #[test]
    fn sound_by_sound_cycle_acoustic_analysis() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(crate::wavetable::Bank::generate(777));

        for syx in crate::preset::PEAK_DIST_03_SYX_ALL {
            engine.reset();
            let (name, patch) = crate::preset::parse_syx_patch(syx).expect("syx parse");

            // Warm-up to past attack time and let filter settle
            let warm_len =
                ((patch.get(P::AmpAttack) / 1000.0 * 48000.0) as usize).clamp(2048, 96000);
            let mut l_warm = vec![0.0; warm_len];
            let mut r_warm = vec![0.0; warm_len];
            engine.process(
                &patch,
                &[Event::NoteOn {
                    note: 60,
                    velocity: 0.95,
                }],
                &mut l_warm,
                &mut r_warm,
            );

            // Render 4096 samples of sustained tone
            let mut l = vec![0.0; 4096];
            let mut r = vec![0.0; 4096];
            engine.process(&patch, &[], &mut l, &mut r);

            let l_rms = rms(&l);
            let r_rms = rms(&r);
            assert!(
                l_rms > 0.005 && r_rms > 0.005,
                "{name}: audio energy too low (L: {l_rms:.4}, R: {r_rms:.4})"
            );

            // Verify bounded samples and absence of non-finite values
            for s in l.iter().chain(r.iter()) {
                assert!(s.is_finite(), "{name}: non-finite sample detected");
                assert!(s.abs() <= 1.25, "{name}: sample out of bounds: {s}");
            }

            // Verify that audio waveform is rich in dynamics and not static silence
            let mut zero_crossings = 0;
            for w in l.windows(2) {
                if (w[0] <= 0.0 && w[1] > 0.0) || (w[0] >= 0.0 && w[1] < 0.0) {
                    zero_crossings += 1;
                }
            }
            assert!(
                zero_crossings >= 4,
                "{name}: insufficient zero crossings ({zero_crossings})"
            );
        }
    }

    #[test]
    fn ota_ladder_self_oscillates_at_high_resonance() {
        let mut filter = OtaFilter::default();
        let sr = 48_000.0;
        let fc = 1000.0;
        let q = 1.0; // Self-oscillation

        // Excite with a single impulse
        let mut out = Vec::with_capacity(4096);
        for i in 0..4096 {
            let inp = if i == 0 { 0.5 } else { 0.0 };
            let s = filter.tick(inp, fc, q, 0, 2, sr);
            out.push(s);
        }

        // The tail (last 1024 samples) must maintain self-oscillation
        let tail = &out[out.len() - 1024..];
        let tail_rms = rms(tail);
        assert!(
            tail_rms > 0.05,
            "4-pole OTA filter failed to sustain self-oscillation (rms: {tail_rms})"
        );
        for s in tail {
            assert!(s.is_finite() && s.abs() <= 1.5);
        }
    }

    #[test]
    fn oxford_triple_saw_enriches_sawtooth_density() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(crate::wavetable::Bank::generate(1));

        let mut patch_single = Patch::default();
        patch_single.set(P::Osc1Shape, 2.0); // Saw
        patch_single.set(P::Osc1ShapeAmt, 0.0); // Single raw saw
        patch_single.set(P::Osc1Level, 1.0);
        patch_single.set(P::Cutoff, 20_000.0);
        patch_single.set(P::Reso, 0.0);

        let mut patch_triple = patch_single.clone();
        patch_triple.set(P::Osc1ShapeAmt, 1.0); // Full Oxford Triple-Saw

        let mut l1 = vec![0.0; 4096];
        let mut r1 = vec![0.0; 4096];
        engine.reset();
        engine.process(
            &patch_single,
            &[Event::NoteOn {
                note: 60,
                velocity: 1.0,
            }],
            &mut l1,
            &mut r1,
        );

        let mut l2 = vec![0.0; 4096];
        let mut r2 = vec![0.0; 4096];
        engine.reset();
        engine.process(
            &patch_triple,
            &[Event::NoteOn {
                note: 60,
                velocity: 1.0,
            }],
            &mut l2,
            &mut r2,
        );

        assert!(rms(&l1) > 0.01);
        assert!(rms(&l2) > 0.01);
        // Triple-saw has phase cancellation and detuning that differs from pure single saw
        let diff: f32 = l1.iter().zip(l2.iter()).map(|(a, b)| (a - b).abs()).sum();
        assert!(
            diff > 10.0,
            "Triple saw did not alter waveform: diff={diff}"
        );
    }

    #[test]
    fn output_stays_bounded_and_finite_at_extremes() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(9));
        let mut patch = Patch::default();
        patch.set(P::Cutoff, 20.0);
        patch.set(P::Reso, 1.0);
        patch.set(P::Drive, 1.0);
        patch.set(P::Dist, 1.0);
        patch.set(P::DelayFeedback, 0.95);
        patch.set(P::DelayMix, 1.0);
        patch.set(P::ReverbMix, 1.0);
        patch.set(P::Volume, 6.0);
        patch.set(P::FilterEnvAmt, -1.0);
        for note in [36, 48, 60, 72, 84] {
            engine.process(
                &patch,
                &[Event::NoteOn {
                    note,
                    velocity: 1.0,
                }],
                &mut vec![0.0; 64],
                &mut vec![0.0; 64],
            );
        }
        for _ in 0..40 {
            let (l, r) = block(&mut engine, &patch, 2048);
            for s in l.iter().chain(r.iter()) {
                assert!(s.is_finite(), "non-finite sample");
                assert!(s.abs() <= 1.2001, "sample {s} out of bounds");
            }
        }
    }

    #[test]
    fn pitch_bend_moves_the_oscillator() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(1));
        let mut patch = Patch::default();
        patch.set(P::AmpAttack, 1.0);
        patch.set(P::AmpDecay, 100.0);
        patch.set(P::AmpSustain, 1.0);
        patch.set(P::Osc1Level, 1.0);
        patch.set(P::Osc1Shape, 0.0);
        patch.set(P::Cutoff, 18_000.0);
        patch.set(P::Reso, 0.0);

        let mut measure = |events: &[Event]| -> f32 {
            engine.reset();
            engine.process(
                &patch,
                &[Event::NoteOn {
                    note: 69,
                    velocity: 1.0,
                }],
                &mut vec![0.0; 512],
                &mut vec![0.0; 512],
            );
            let mut l = vec![0.0; 48_000];
            let mut r = vec![0.0; 48_000];
            engine.process(&patch, events, &mut l, &mut r);
            let mut crossings = 0;
            for w in l.windows(2) {
                if w[0] <= 0.0 && w[1] > 0.0 {
                    crossings += 1;
                }
            }
            crossings as f32
        };

        let base = measure(&[]);
        let bent = measure(&[Event::PitchBend { normalized: 1.0 }]);
        assert!(
            bent > base * 1.05,
            "bend did not raise pitch: {base} vs {bent}"
        );
    }

    #[test]
    fn every_factory_preset_renders_finite_audio() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(1));
        for preset in crate::preset::FACTORY {
            engine.reset();
            let patch = preset.patch();
            engine.process(
                &patch,
                &[Event::NoteOn {
                    note: 60,
                    velocity: 0.9,
                }],
                &mut vec![0.0; 64],
                &mut vec![0.0; 64],
            );
            let (l, r) = block(&mut engine, &patch, 96_000);
            let energy = rms(&l);
            assert!(
                energy.is_finite() && energy > 1e-4,
                "{} rendered silence (rms {energy})",
                preset.name
            );
            assert!(
                l.iter().chain(r.iter()).all(|s| s.is_finite()),
                "{} produced a non-finite sample",
                preset.name
            );
        }
    }

    #[test]
    fn hold_keeps_the_envelope_at_full_before_decay() {
        let mut env = Adsr::new(48_000.0);
        env.set_times(0.001, 0.10, 0.001, 0.0, 0.05);
        env.gate_on();
        // 50 ms in: attack is done and the 100 ms hold is still running.
        for _ in 0..2_400 {
            env.next();
        }
        assert!(env.level > 0.99, "hold level {}", env.level);
        // 150 ms in: the hold has ended and the 1 ms decay has reached zero.
        for _ in 0..4_800 {
            env.next();
        }
        assert!(env.level < 0.05, "decay after hold: {}", env.level);
    }

    #[test]
    fn sample_and_hold_lfo_stays_on_one_value_per_cycle() {
        let mut lfo = Lfo::new(7);
        lfo.retrigger(7);
        let mut samples = Vec::with_capacity(24_000);
        for _ in 0..24_000 {
            samples.push(lfo.advance(2.0, 4, 48_000.0, 0.0));
        }
        // 2 Hz at 48 kHz: one step every 24,000 samples, so this window holds
        // a single value.
        let first = samples[0];
        assert!(samples.iter().all(|s| (*s - first).abs() < 1e-6));
    }

    #[test]
    fn render_is_faster_than_real_time() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(5));
        let mut patch = Patch::default();
        patch.set(P::Polyphony, 8.0);
        for note in 48..56 {
            engine.process(
                &patch,
                &[Event::NoteOn {
                    note,
                    velocity: 0.8,
                }],
                &mut [0.0; 32],
                &mut [0.0; 32],
            );
        }
        let frames = 48_000 * 2;
        let start = Instant::now();
        let _ = block(&mut engine, &patch, frames);
        let elapsed = start.elapsed().as_secs_f32();
        // Two seconds of audio in well under two seconds: a comfortable margin
        // for debug builds on shared CI runners.
        assert!(elapsed < 1.5, "8 voices took {elapsed:.3}s for 2s of audio");
    }

    #[test]
    fn tnt_sadtouch_fidelity_analysis() {
        let mut engine = Engine::new(48_000.0);
        let bank = crate::wavetable::Bank::generate(777);
        engine.set_bank(bank);

        let syx_bytes = include_bytes!("../../../PeakDist03/TnTSadtouch.syx");
        let (name, patch) = crate::preset::parse_syx_patch(syx_bytes).expect("parse syx");
        assert_eq!(name, "TnT Sadtouch");

        let sample_rate = 48000;
        let warm_len = (patch.get(P::AmpAttack) / 1000.0 * sample_rate as f32) as usize;
        let mut l_warm = vec![0.0; warm_len];
        let mut r_warm = vec![0.0; warm_len];

        let events = [
            Event::NoteOn {
                note: 48,
                velocity: 0.8,
            },
            Event::NoteOn {
                note: 60,
                velocity: 0.8,
            },
            Event::NoteOn {
                note: 63,
                velocity: 0.8,
            },
            Event::NoteOn {
                note: 70,
                velocity: 0.8,
            },
        ];
        engine.process(&patch, &events, &mut l_warm, &mut r_warm);

        let mut left = vec![0.0f32; 4096];
        let mut right = vec![0.0f32; 4096];
        engine.process(&patch, &[], &mut left, &mut right);

        let l_rms = rms(&left);
        let r_rms = rms(&right);
        assert!(l_rms > 0.02 && r_rms > 0.02, "L: {l_rms}, R: {r_rms}");
        assert!(
            (l_rms - r_rms).abs() < 0.03,
            "Imbalanced stereo: L {l_rms}, R {r_rms}"
        );
        for (&l, &r) in left.iter().zip(right.iter()) {
            assert!(l.is_finite() && r.is_finite());
            assert!(l.abs() <= 1.25 && r.abs() <= 1.25);
        }
    }

    #[test]
    fn v12_vsync_and_saw_density_alter_oscillator_timbre() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(1));

        let mut base_patch = Patch::default();
        base_patch.set(P::Osc1Shape, 2.0);
        base_patch.set(P::Osc1Level, 1.0);
        base_patch.set(P::Cutoff, 18_000.0);
        base_patch.set(P::Reso, 0.0);
        base_patch.set(P::Drift, 0.0);
        base_patch.set(P::Diverge, 0.0);

        let mut vsync_patch = base_patch.clone();
        vsync_patch.set(P::Osc1Vsync, 0.65);

        let mut dens_patch = base_patch.clone();
        dens_patch.set(P::Osc1SawDensity, 0.80);
        dens_patch.set(P::SawDensityDetune, 0.60);

        let render = |eng: &mut Engine, p: &Patch| -> Vec<f32> {
            eng.reset();
            let mut l = vec![0.0; 8192];
            let mut r = vec![0.0; 8192];
            eng.process(
                p,
                &[Event::NoteOn {
                    note: 60,
                    velocity: 1.0,
                }],
                &mut l,
                &mut r,
            );
            l
        };

        let a = render(&mut engine, &base_patch);
        let b = render(&mut engine, &vsync_patch);
        let c = render(&mut engine, &dens_patch);
        assert!(rms(&b) > 0.01);
        assert!(rms(&c) > 0.01);
        let diff_vsync: f32 = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()).sum();
        let diff_dens: f32 = a.iter().zip(c.iter()).map(|(x, y)| (x - y).abs()).sum();
        assert!(diff_vsync > 20.0, "vsync diff too small: {diff_vsync}");
        assert!(diff_dens > 20.0, "saw density diff too small: {diff_dens}");
    }

    #[test]
    fn v12_post_filter_dist_unison_and_mod_matrix_work() {
        let mut engine = Engine::new(48_000.0);
        engine.set_bank(Bank::generate(3));

        let mut patch = Patch::default();
        patch.set(P::Osc1Level, 0.8);
        patch.set(P::Cutoff, 400.0);
        patch.set(P::Reso, 0.35);
        patch.set(P::PostFilterDist, 0.85);
        patch.set(P::UnisonVoices, 4.0);
        patch.set(P::UnisonDetune, 0.50);
        patch.set(P::UnisonSpread, 0.90);
        patch.set(P::ReverbMix, 0.55);
        patch.set(P::ReverbSize, 0.85);
        patch.set(P::Chorus, 0.45);
        patch.set(P::ChorusType, 2.0); // Ensemble
        patch.set_mod_slot(
            0,
            ModSlot::new(
                ModSource::ModWheel,
                ModSource::Direct,
                0.9,
                ModDest::FilterCutoff,
            ),
        );

        let mut l1 = vec![0.0; 4096];
        let mut r1 = vec![0.0; 4096];
        engine.process(
            &patch,
            &[
                Event::ModWheel { value: 0.0 },
                Event::NoteOn {
                    note: 48,
                    velocity: 0.9,
                },
            ],
            &mut l1,
            &mut r1,
        );
        assert_eq!(engine.active_voices(), 4, "unison 4 should spawn 4 voices");
        let stereo_diff: f32 = l1.iter().zip(r1.iter()).map(|(a, b)| (a - b).abs()).sum();
        assert!(stereo_diff > 5.0, "unison + FX should widen stereo image");

        // Opening mod wheel routes through mod matrix to filter cutoff.
        let mut l2 = vec![0.0; 4096];
        let mut r2 = vec![0.0; 4096];
        engine.process(&patch, &[Event::ModWheel { value: 1.0 }], &mut l2, &mut r2);
        assert!(rms(&l2) > 0.01 && rms(&r2) > 0.01);
        assert!(l2.iter().chain(r2.iter()).all(|s| s.is_finite()));
    }

    #[test]
    fn v12_syx_parser_decodes_exact_mod_matrix_and_post_drive() {
        let (_, sad) =
            crate::preset::parse_syx_patch(crate::preset::TNT_SADTOUCH_SYX).expect("parse");
        let active_slots = sad.mod_matrix.iter().filter(|s| s.is_active()).count();
        assert!(
            active_slots >= 5,
            "expected TnT Sadtouch to decode mod matrix slots, got {active_slots}"
        );
        assert!(sad.get(P::Drive) > 0.35);

        let (_, careful) =
            crate::preset::parse_syx_patch(crate::preset::TNT_DIST_CAREFULL_SYX).expect("parse");
        assert!(careful.get(P::Drive) > 0.95);
        assert!(careful.get(P::PostFilterDist) > 0.95);
        assert!(careful.get(P::Dist) > 0.95);
    }
}
