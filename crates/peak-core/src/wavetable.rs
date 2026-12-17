//! A mip-mapped wavetable bank built the way Peak describes its oscillators.
//!
//! Each of the twelve tables is a bank of five waveforms, and the oscillator's
//! SHAPE control interpolates across those five columns. Tables are band-limited
//! by construction: every mip level is synthesised additively with half the
//! harmonics of the level below, which keeps aliasing down without per-sample
//! filtering.
//!
//! The eight factory tables are original procedural approximations of the
//! classic Peak shapes. They are not Novation's wavetable data: the hardware's
//! tables are proprietary and never appear in the firmware image. The four user
//! tables are derived deterministically from the firmware digest, so a given
//! `.syx` always produces the same bank.

use std::sync::Arc;

pub const TABLE_SIZE: usize = 2048;
pub const MIP_LEVELS: usize = 10;
/// Peak's wavetables are banks of five waveforms; SHAPE sweeps across them.
pub const FRAMES: usize = 5;
/// Harmonics in the widest table. Halved once per mip level.
const MAX_HARMONICS: usize = TABLE_SIZE / 2;

pub const FACTORY_TABLES: usize = 60;
pub const USER_TABLES: usize = 4;
pub const TABLES: usize = FACTORY_TABLES + USER_TABLES;

#[derive(Clone)]
struct Table {
    /// `FRAMES` band-limited cycles per mip level, stored back to back.
    levels: Vec<Box<[f32]>>,
}

impl Table {
    #[inline]
    fn read(&self, level: usize, frame: f32, phase: f32) -> f32 {
        let data = &self.levels[level.min(self.levels.len() - 1)];
        let frame = frame.clamp(0.0, (FRAMES - 1) as f32);
        let f0 = frame.floor() as usize;
        let frac = frame - f0 as f32;
        let f1 = (f0 + 1).min(FRAMES - 1);

        let x = phase.rem_euclid(1.0) * TABLE_SIZE as f32;
        let i0 = x as usize & (TABLE_SIZE - 1);
        let phase_frac = x - x.floor();
        let i1 = (i0 + 1) & (TABLE_SIZE - 1);

        let read_frame = |index: usize| {
            let base = index * TABLE_SIZE;
            let a = data[base + i0];
            let b = data[base + i1];
            a + (b - a) * phase_frac
        };

        let a = read_frame(f0);
        if f1 == f0 || frac <= 0.0 {
            a
        } else {
            a + (read_frame(f1) - a) * frac
        }
    }
}

pub struct Bank {
    tables: Vec<Table>,
    seed: u64,
}

impl Bank {
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Mip level for a given fundamental, so the table's top harmonic stays
    /// below Nyquist.
    #[inline]
    pub fn level_for(sample_rate: f32, freq: f32) -> usize {
        let nyquist = sample_rate * 0.5;
        let f = freq.abs().max(1.0);
        let ratio = f * MAX_HARMONICS as f32 / nyquist;
        if ratio <= 1.0 {
            return 0;
        }
        let level = ratio.log2().floor() as usize + 1;
        level.min(MIP_LEVELS - 1)
    }

    /// Read one table at an explicit frame position (0..=4).
    #[inline]
    pub fn sample(&self, table: usize, frame: f32, level: usize, phase: f32) -> f32 {
        self.tables[table % self.tables.len()].read(level, frame, phase)
    }

    /// Read a table with Peak's bipolar SHAPE control: -1 is column 0, 0 is the
    /// middle column, +1 is column 4.
    #[inline]
    pub fn sample_shape(&self, table: usize, shape: f32, level: usize, phase: f32) -> f32 {
        let frame = (shape.clamp(-1.0, 1.0) + 1.0) * 0.5 * (FRAMES - 1) as f32;
        self.sample(table, frame, level, phase)
    }

    /// Crossfade between two table numbers at the same SHAPE position. This is
    /// what the oscillator does when the wave selector is between detents.
    #[inline]
    pub fn sample_morph(
        &self,
        a: usize,
        b: usize,
        morph: f32,
        shape: f32,
        level: usize,
        phase: f32,
    ) -> f32 {
        let sa = self.sample_shape(a, shape, level, phase);
        if b == a || morph <= 0.0 {
            return sa;
        }
        let sb = self.sample_shape(b, shape, level, phase);
        sa + (sb - sa) * morph
    }

    /// One cycle of one frame, at the widest mip level, for the panel's scope.
    pub fn cycle(&self, table: usize, frame: usize) -> &[f32] {
        let data = &self.tables[table % self.tables.len()].levels[0];
        let frame = frame.min(FRAMES - 1);
        &data[frame * TABLE_SIZE..(frame + 1) * TABLE_SIZE]
    }

    /// All five frames of a table, downsampled for a GUI scope. Allocating here
    /// is fine: this is only called by the editor, never by `process()`.
    pub fn cycles(&self, table: usize, samples: usize) -> Vec<Vec<f32>> {
        let samples = samples.clamp(2, TABLE_SIZE);
        (0..FRAMES)
            .map(|frame| {
                let cycle = self.cycle(table, frame);
                (0..samples)
                    .map(|i| {
                        let x = i as f32 / samples as f32 * TABLE_SIZE as f32;
                        let i0 = x as usize & (TABLE_SIZE - 1);
                        let i1 = (i0 + 1) & (TABLE_SIZE - 1);
                        let frac = x - x.floor();
                        cycle[i0] + (cycle[i1] - cycle[i0]) * frac
                    })
                    .collect()
            })
            .collect()
    }

    /// The interpolated waveform the oscillator is currently playing.
    pub fn morph_cycle(&self, table: usize, shape: f32, samples: usize) -> Vec<f32> {
        let samples = samples.clamp(2, TABLE_SIZE);
        (0..samples)
            .map(|i| self.sample_shape(table, shape, 0, i as f32 / samples as f32))
            .collect()
    }

    /// Build the whole bank. Fast radix-2 IFFT synthesis builds all 64
    /// 5-frame mip-mapped tables in a few tens of milliseconds off the audio thread.
    pub fn generate(seed: u64) -> Arc<Bank> {
        let mut tables = Vec::with_capacity(TABLES);
        for frames in factory_specs() {
            tables.push(synth(&frames));
        }
        let mut rng = SplitMix64::new(seed);
        for _ in 0..USER_TABLES {
            tables.push(synth(&user_frames(&mut rng)));
        }
        Arc::new(Bank { tables, seed })
    }

    /// Return a new [`Bank`] with one of the 4 user slots (`0..USER_TABLES`)
    /// replaced by a band-limited 5-frame wavetable parsed from a `.wav` file
    /// (16-bit PCM, 24-bit PCM, or 32-bit IEEE float, mono or stereo).
    pub fn with_user_wav(&self, slot: usize, wav_bytes: &[u8]) -> Result<Arc<Bank>, String> {
        if slot >= USER_TABLES {
            return Err(format!(
                "user wavetable slot {slot} out of range (0..{USER_TABLES})"
            ));
        }
        let table = parse_wav_table(wav_bytes)?;
        let mut tables = self.tables.clone();
        tables[FACTORY_TABLES + slot] = table;
        Ok(Arc::new(Bank {
            tables,
            seed: self.seed,
        }))
    }
}

struct Harmonics {
    /// (harmonic number, amplitude) pairs, phases are fixed per spec.
    amps: Vec<(usize, f32)>,
    /// Per-harmonic phase offset in cycles; used by the seeded user tables.
    phases: Vec<f32>,
}

impl Harmonics {
    fn new() -> Self {
        Self {
            amps: Vec::new(),
            phases: Vec::new(),
        }
    }

    fn add(&mut self, h: usize, amp: f32) {
        if amp.abs() > 1e-5 && h < MAX_HARMONICS {
            self.amps.push((h, amp));
        }
    }
}

fn sine_frame() -> Harmonics {
    let mut spec = Harmonics::new();
    spec.add(1, 1.0);
    for (h, a) in [(2, 0.16), (3, 0.09), (4, 0.03)] {
        spec.add(h, a);
    }
    spec
}

fn triangle_frame(limit: usize, even: f32) -> Harmonics {
    let mut spec = Harmonics::new();
    for h in (1..limit).step_by(2) {
        let sign = if (h / 2) % 2 == 0 { 1.0 } else { -1.0 };
        spec.add(h, sign / (h * h) as f32);
    }
    if even > 0.0 {
        for h in (2..limit).step_by(2) {
            spec.add(h, even / (h * h) as f32);
        }
    }
    spec
}

fn saw_frame(limit: usize, tilt: f32, even_boost: f32) -> Harmonics {
    let mut spec = Harmonics::new();
    for h in 1..limit {
        let even = if h % 2 == 0 { 1.0 + even_boost } else { 1.0 };
        spec.add(h, even / (h as f32).powf(tilt));
    }
    spec
}

fn square_frame(limit: usize, tilt: f32, even: f32) -> Harmonics {
    let mut spec = Harmonics::new();
    for h in (1..limit).step_by(2) {
        spec.add(h, 1.0 / (h as f32).powf(tilt));
    }
    if even > 0.0 {
        for h in (2..limit).step_by(2) {
            spec.add(h, even / h as f32);
        }
    }
    spec
}

fn pulse_frame(duty: f32) -> Harmonics {
    let mut spec = Harmonics::new();
    for h in 1..MAX_HARMONICS {
        let amp = pulse_amp(h, duty);
        spec.add(h, amp);
    }
    spec
}

fn harmonic_frame(tilt: f32) -> Harmonics {
    let mut spec = Harmonics::new();
    for h in 1..512 {
        spec.add(h, 1.0 / (h as f32).powf(tilt));
    }
    spec
}

fn formant_frame(center: f32) -> Harmonics {
    let mut spec = Harmonics::new();
    for h in 1..256 {
        let f = h as f32;
        let a = gauss(f, center, center * 0.35) + 0.55 * gauss(f, center * 2.3, center * 0.5);
        if a > 1e-3 {
            spec.add(h, a / f.sqrt());
        }
    }
    spec
}

fn factory_specs() -> Vec<[Harmonics; FRAMES]> {
    let mut specs = Vec::with_capacity(FACTORY_TABLES);

    // SINE: a clean centre column with progressively more edge either side.
    specs.push(std::array::from_fn(|frame| match frame {
        0 => sine_frame(),
        1 => {
            let mut s = Harmonics::new();
            s.add(1, 1.0);
            s.add(3, 0.04);
            s
        }
        2 => {
            let mut s = Harmonics::new();
            s.add(1, 1.0);
            s
        }
        3 => {
            let mut s = Harmonics::new();
            s.add(1, 1.0);
            s.add(3, 0.18);
            s.add(5, 0.08);
            s
        }
        _ => {
            let mut s = Harmonics::new();
            s.add(1, 1.0);
            s.add(2, 0.24);
            s.add(3, 0.30);
            s.add(4, 0.14);
            s.add(5, 0.08);
            s
        }
    }));

    // TRI: the centre is the classic triangle; the sides bend toward saw and
    // square spectra.
    specs.push(std::array::from_fn(|frame| match frame {
        0 => triangle_frame(17, 0.0),
        1 => triangle_frame(64, 0.0),
        2 => triangle_frame(MAX_HARMONICS, 0.0),
        3 => triangle_frame(MAX_HARMONICS, 0.10),
        _ => square_frame(MAX_HARMONICS, 1.0, 0.0),
    }));

    // SAW: soft at the bottom of the SHAPE range, dense and bright at the top.
    specs.push(std::array::from_fn(|frame| match frame {
        0 => saw_frame(17, 1.0, 0.0),
        1 => saw_frame(64, 1.0, 0.0),
        2 => saw_frame(MAX_HARMONICS, 1.0, 0.0),
        3 => saw_frame(MAX_HARMONICS, 0.92, 0.20),
        _ => saw_frame(MAX_HARMONICS, 0.80, 0.0),
    }));

    // SQUARE: the centre is a true 1:1 square; the extremes add even harmonics
    // and high-end bite.
    specs.push(std::array::from_fn(|frame| match frame {
        0 => square_frame(17, 1.0, 0.0),
        1 => square_frame(64, 1.0, 0.0),
        2 => square_frame(MAX_HARMONICS, 1.0, 0.0),
        3 => square_frame(MAX_HARMONICS, 1.0, 0.10),
        _ => square_frame(MAX_HARMONICS, 0.82, 0.0),
    }));

    // PULSE 25 / PULSE 12: SHAPE is pulse width. Centre columns match the name.
    specs.push(std::array::from_fn(|frame| {
        let duty = [0.50, 0.36, 0.25, 0.15, 0.08][frame];
        pulse_frame(duty)
    }));
    specs.push(std::array::from_fn(|frame| {
        let duty = [0.40, 0.25, 0.12, 0.06, 0.03][frame];
        pulse_frame(duty)
    }));

    // HARMONIC: a full spectrum whose tilt changes across columns.
    specs.push(std::array::from_fn(|frame| {
        harmonic_frame(1.0 + frame as f32 * 0.22)
    }));

    // FORMANT: a moving vowel-like peak.
    specs.push(std::array::from_fn(|frame| {
        formant_frame([4.0, 7.0, 11.0, 16.0, 22.0][frame])
    }));

    // 8..=59: 52 additional Peak-inspired procedural 5-frame wavetables.
    // Every frame guarantees a non-zero fundamental so high mip levels stay active.
    let add_custom = |specs: &mut Vec<[Harmonics; FRAMES]>, f: &dyn Fn(usize, &mut Harmonics)| {
        specs.push(std::array::from_fn(|frame| {
            let mut s = Harmonics::new();
            f(frame, &mut s);
            if !s.amps.iter().any(|&(h, a)| h == 1 && a.abs() > 1e-3) {
                s.add(1, 0.15);
            }
            s
        }));
    };

    // 8: BS SINE (Bass Station warm driven sine -> folded)
    add_custom(&mut specs, &|fr, s| {
        let drive = 0.05 + fr as f32 * 0.22;
        s.add(1, 1.0);
        for h in 2..=12 {
            s.add(h, drive.powf((h - 1) as f32 * 0.7) / h as f32);
        }
    });
    // 9: OCTAVES (sub/fundamental/octaves stack)
    add_custom(&mut specs, &|fr, s| {
        for k in 0..=(fr + 2) {
            let h = 1usize << k;
            s.add(h, 1.0 / (1.0 + k as f32 * 0.45));
        }
    });
    // 10: CHORDS (root, fifth, octave, third, seventh harmonics)
    add_custom(&mut specs, &|fr, s| {
        let ratios: &[&[usize]] = &[
            &[1, 2, 3, 4],
            &[1, 2, 3, 5, 6],
            &[1, 3, 4, 5, 6, 8],
            &[1, 3, 5, 7, 9, 12],
            &[1, 2, 3, 5, 7, 9, 11, 15],
        ];
        for (idx, &h) in ratios[fr].iter().enumerate() {
            s.add(h, 1.0 / (1.0 + idx as f32 * 0.35));
        }
    });
    // 11: ORGAN (drawbar registrations)
    add_custom(&mut specs, &|fr, s| {
        let bars: [(usize, [f32; 5]); 8] = [
            (1, [1.0, 1.0, 0.9, 0.8, 1.0]),
            (2, [0.4, 0.8, 1.0, 0.9, 1.0]),
            (3, [0.1, 0.5, 0.8, 0.9, 0.8]),
            (4, [0.0, 0.3, 0.7, 1.0, 0.9]),
            (6, [0.0, 0.1, 0.4, 0.7, 0.8]),
            (8, [0.0, 0.0, 0.3, 0.6, 0.9]),
            (10, [0.0, 0.0, 0.1, 0.4, 0.7]),
            (12, [0.0, 0.0, 0.0, 0.3, 0.8]),
        ];
        for (h, vals) in bars {
            s.add(h, vals[fr]);
        }
    });
    // 12: E.PIANO (tine + bell partials)
    add_custom(&mut specs, &|fr, s| {
        s.add(1, 1.0);
        s.add(2, 0.35 + fr as f32 * 0.08);
        s.add(3, 0.15 + fr as f32 * 0.10);
        s.add(7, 0.04 + fr as f32 * 0.12);
        s.add(14, fr as f32 * 0.08);
        s.add(21, fr as f32 * 0.05);
    });
    // 13: VOX OOO (ooh -> eee vowel morph)
    add_custom(&mut specs, &|fr, s| {
        let f1 = [2.2, 2.5, 3.0, 2.8, 2.2][fr];
        let f2 = [5.5, 7.5, 11.0, 15.0, 19.0][fr];
        for h in 1..64 {
            let x = h as f32;
            let a = gauss(x, f1, 1.4) + 0.65 * gauss(x, f2, 2.4);
            s.add(h, a / x.powf(0.4));
        }
    });
    // 14: VOX YAH (aah -> eee vowel morph)
    add_custom(&mut specs, &|fr, s| {
        let f1 = [5.5, 5.0, 4.2, 3.2, 2.4][fr];
        let f2 = [9.0, 11.5, 14.5, 17.5, 21.0][fr];
        for h in 1..72 {
            let x = h as f32;
            let a = gauss(x, f1, 1.8) + 0.75 * gauss(x, f2, 2.8);
            s.add(h, a / x.powf(0.35));
        }
    });
    // 15: WINDS (clarinet / reed odd-dominant -> brassy)
    add_custom(&mut specs, &|fr, s| {
        let even = fr as f32 * 0.18;
        let max_h = 9 + fr * 8;
        for h in 1..=max_h {
            let w = if h % 2 == 1 { 1.0 } else { even };
            s.add(h, w / (h as f32).powf(1.25 - fr as f32 * 0.08));
        }
    });
    // 16: SOFTCLAV (plucked comb notch)
    add_custom(&mut specs, &|fr, s| {
        let notch = 0.14 + fr as f32 * 0.07;
        for h in 1..64 {
            let amp = (std::f32::consts::PI * h as f32 * notch).sin().abs() / (h as f32).powf(0.95);
            s.add(h, amp);
        }
    });
    // 17: STRING (bowed string saw + body resonance)
    add_custom(&mut specs, &|fr, s| {
        let peak = 3.0 + fr as f32 * 2.5;
        for h in 1..96 {
            let x = h as f32;
            let body = 0.4 + 0.9 * gauss(x, peak, 2.2) + 0.5 * gauss(x, peak * 2.2, 3.5);
            s.add(h, body / x.powf(1.05));
        }
    });
    // 18: BASSORGN (hollow percussive bass organ)
    add_custom(&mut specs, &|fr, s| {
        s.add(1, 1.0);
        s.add(2, 0.7 - fr as f32 * 0.08);
        s.add(3, 0.5 + fr as f32 * 0.12);
        s.add(4, 0.2 + fr as f32 * 0.10);
        s.add(6, fr as f32 * 0.14);
        s.add(9, fr as f32 * 0.10);
    });
    // 19..=59: 41 distinct procedural Peak-character wavetables (Acid, Buzzy,
    // Choral, Deep, Dub, Flame, GlassSaw, Glassy, Grime, Heavy, Ladders, Lead,
    // Modem, Monster, Screech, SeaBase, Spirals, Steel, Sunrise, Swell, Thicker,
    // Tides, Tokyo, V.Chord, Vocaloid, Vowelled, WeirdVox, Yeah, Zing, Tubey,
    // Wobbler, Didgery, Harsh, Carousel, Climbing, FM Bell, Brass, Metallic,
    // Hollow, Sub Harm, Shimmer).
    let profiles: [(f32, f32, f32, usize, f32); 41] = [
        // (tilt, formant_base, formant_step, stride, odd_bias)
        (0.75, 5.0, 3.5, 1, 0.15),  // 19 ACID
        (0.65, 9.0, 4.0, 1, 0.30),  // 20 BUZZY
        (1.15, 3.5, 2.2, 1, 0.00),  // 21 CHORAL
        (1.45, 2.0, 1.0, 1, -0.20), // 22 DEEP
        (1.25, 3.0, 1.5, 2, 0.40),  // 23 DUB
        (0.82, 6.0, 5.0, 1, 0.25),  // 24 FLAME
        (0.88, 12.0, 4.5, 1, 0.00), // 25 GLASSSAW
        (1.05, 10.0, 6.0, 2, 0.10), // 26 GLASSY
        (0.62, 7.0, 3.0, 1, 0.55),  // 27 GRIME
        (0.78, 4.0, 2.0, 1, -0.35), // 28 HEAVY
        (0.95, 4.0, 4.0, 2, 0.20),  // 29 LADDERS
        (0.85, 6.0, 2.5, 1, 0.10),  // 30 LEAD
        (0.70, 14.0, 5.5, 3, 0.35), // 31 MODEM
        (0.68, 3.0, 2.8, 1, -0.45), // 32 MONSTER
        (0.55, 16.0, 7.0, 1, 0.60), // 33 SCREECH
        (1.30, 2.5, 1.8, 2, -0.25), // 34 SEABASE
        (0.92, 5.0, 6.0, 3, 0.15),  // 35 SPIRALS
        (0.72, 11.0, 5.0, 2, 0.45), // 36 STEEL
        (1.10, 4.5, 3.2, 1, -0.10), // 37 SUNRISE
        (1.20, 3.5, 2.5, 1, 0.05),  // 38 SWELL
        (0.86, 3.0, 1.8, 1, -0.15), // 39 THICKER
        (1.08, 6.0, 3.8, 2, -0.05), // 40 TIDES
        (0.80, 13.0, 4.2, 3, 0.25), // 41 TOKYO
        (1.00, 5.0, 2.0, 2, 0.00),  // 42 V.CHORD
        (0.90, 8.0, 3.6, 1, 0.10),  // 43 VOCALOID
        (1.02, 4.0, 3.0, 1, 0.00),  // 44 VOWELLED
        (0.84, 7.5, 4.8, 2, 0.30),  // 45 WEIRDVOX
        (0.96, 6.5, 3.4, 1, -0.10), // 46 YEAH
        (0.66, 15.0, 6.0, 2, 0.50), // 47 ZING
        (1.18, 2.8, 1.6, 1, -0.30), // 48 TUBEY
        (0.94, 4.2, 3.5, 2, 0.20),  // 49 WOBBLER
        (0.88, 5.5, 2.2, 1, 0.35),  // 50 DIDGERY
        (0.58, 10.0, 5.5, 1, 0.65), // 51 HARSH
        (1.04, 6.0, 4.0, 3, -0.15), // 52 CAROUSEL
        (0.90, 3.0, 5.2, 1, 0.10),  // 53 CLIMBING
        (0.76, 12.0, 5.0, 3, 0.40), // 54 FM BELL
        (0.92, 4.0, 2.4, 1, 0.05),  // 55 BRASS
        (0.64, 14.0, 6.5, 3, 0.55), // 56 METALLIC
        (1.12, 3.5, 2.0, 2, 0.70),  // 57 HOLLOW
        (1.32, 2.0, 1.4, 1, -0.40), // 58 SUB HARM
        (0.88, 16.0, 6.0, 2, 0.15), // 59 SHIMMER
    ];
    for (idx, &(tilt, fbase, fstep, stride, odd_bias)) in profiles.iter().enumerate() {
        let mut prng = SplitMix64::new(0x5045_414B_0000_0000 ^ (idx as u64 + 19));
        let phase_seed: Vec<f32> = (0..128).map(|_| prng.next_f32() * 0.25).collect();
        specs.push(std::array::from_fn(|frame| {
            let mut s = Harmonics::new();
            let center = fbase + frame as f32 * fstep;
            let width = (center * 0.38).max(1.8);
            let max_h = (32 + frame * 24).min(128);
            s.add(1, 0.55 + 0.25 * (1.0 - frame as f32 * 0.12));
            s.phases.push(0.0);
            let mut h = 2usize;
            while h < max_h {
                let x = h as f32;
                let peak1 = gauss(x, center, width);
                let peak2 = 0.55 * gauss(x, center * 2.1, width * 1.4);
                let base_spec = 0.30 / x.powf(tilt);
                let parity = if h % 2 == 1 {
                    1.0 + odd_bias.max(0.0)
                } else {
                    1.0 + (-odd_bias).max(0.0)
                };
                let amp = (base_spec + (peak1 + peak2) / x.powf(tilt * 0.65)) * parity;
                if amp > 2e-3 {
                    s.add(h, amp);
                    s.phases.push(phase_seed[h] + frame as f32 * 0.04);
                }
                h += stride.max(1);
            }
            s
        }));
    }

    specs
}

fn pulse_amp(h: usize, duty: f32) -> f32 {
    let d = std::f32::consts::PI * h as f32 * duty;
    (2.0 / (h as f32 * std::f32::consts::PI)) * d.sin()
}

fn gauss(x: f32, mu: f32, sigma: f32) -> f32 {
    (-0.5 * ((x - mu) / sigma).powi(2)).exp()
}

fn user_frames(rng: &mut SplitMix64) -> [Harmonics; FRAMES] {
    let roll = rng.next_f32();
    let limit = 24 + (roll * 56.0) as usize;
    let base: Vec<(usize, f32, f32)> = (1..=limit)
        .map(|h| {
            (
                h,
                rng.next_f32().powf(2.2) / (h as f32).powf(1.25),
                rng.next_f32(),
            )
        })
        .collect();

    std::array::from_fn(|frame| {
        let mut spec = Harmonics::new();
        let tilt = 0.85 + frame as f32 * 0.14;
        for &(h, amp, phase) in &base {
            let jitter = 0.65 + 0.35 * rng.next_f32();
            spec.add(h, amp * jitter / tilt);
            spec.phases.push(phase + frame as f32 * 0.08);
        }
        spec
    })
}

/// In-place radix-2 Cooley-Tukey FFT (`inverse = false`) or IFFT (`inverse = true`).
/// `re.len()` and `im.len()` must be identical powers of two.
fn fft_inplace(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0f32 } else { -1.0f32 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = sign * std::f32::consts::TAU / len as f32;
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        for start in (0..n).step_by(len) {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * w_re - im[start + k + half] * w_im;
                let v_im = re[start + k + half] * w_im + im[start + k + half] * w_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / n as f32;
        for (r, i) in re.iter_mut().zip(im.iter_mut()) {
            *r *= inv_n;
            *i *= inv_n;
        }
    }
}

fn normalise_cycle(slice: &mut [f32]) {
    let mean = slice.iter().sum::<f32>() / slice.len() as f32;
    let mut peak = 0.0f32;
    for sample in slice.iter_mut() {
        *sample -= mean;
        peak = peak.max(sample.abs());
    }
    if peak > 1e-6 {
        let scale = 0.99 / peak;
        for sample in slice.iter_mut() {
            *sample *= scale;
        }
    } else {
        // Fallback to a clean fundamental sine so no mip level is ever silent.
        let n = slice.len() as f32;
        for (i, sample) in slice.iter_mut().enumerate() {
            *sample = 0.99 * (std::f32::consts::TAU * i as f32 / n).sin();
        }
    }
}

/// Fast radix-2 IFFT synthesis of one table, one mip level at a time. Each
/// frame is normalised independently so morphing never produces a loudness jump.
fn synth(frames: &[Harmonics; FRAMES]) -> Table {
    let mut levels = Vec::with_capacity(MIP_LEVELS);
    let mut re = vec![0.0f32; TABLE_SIZE];
    let mut im = vec![0.0f32; TABLE_SIZE];

    for level in 0..MIP_LEVELS {
        let limit = (MAX_HARMONICS >> level).max(1);
        let mut buf = vec![0.0f32; FRAMES * TABLE_SIZE];

        for (frame, spec) in frames.iter().enumerate() {
            re.fill(0.0);
            im.fill(0.0);
            for (i, &(h, amp)) in spec.amps.iter().enumerate() {
                if h == 0 || h >= MAX_HARMONICS {
                    continue;
                }
                if h > limit {
                    continue;
                }
                // `Re(X[h] * exp(+i * w * n)) = amp * sin(w * n + phi)`
                let phi = spec.phases.get(i).copied().unwrap_or(0.0) * std::f32::consts::TAU;
                re[h] += amp * phi.sin();
                im[h] -= amp * phi.cos();
            }
            fft_inplace(&mut re, &mut im, true);
            let base = frame * TABLE_SIZE;
            buf[base..base + TABLE_SIZE].copy_from_slice(&re);
            normalise_cycle(&mut buf[base..base + TABLE_SIZE]);
        }

        levels.push(buf.into_boxed_slice());
    }
    Table { levels }
}

/// Parse a mono or stereo `.wav` file (16-bit PCM, 24-bit PCM, or 32-bit float)
/// into a 5-frame mip-mapped band-limited [`Table`].
fn parse_wav_table(bytes: &[u8]) -> Result<Table, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_string());
    }
    let mut pos = 12usize;
    let mut audio_format = 0u16;
    let mut channels = 0u16;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        pos += 8;
        if pos + size > bytes.len() {
            return Err("truncated WAV chunk".to_string());
        }
        if id == b"fmt " && size >= 16 {
            audio_format = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
            channels = u16::from_le_bytes([bytes[pos + 2], bytes[pos + 3]]);
            bits_per_sample = u16::from_le_bytes([bytes[pos + 14], bytes[pos + 15]]);
        } else if id == b"data" {
            data_slice = Some(&bytes[pos..pos + size]);
        }
        pos += size + (size & 1);
    }

    let raw = data_slice.ok_or_else(|| "WAV missing data chunk".to_string())?;
    if channels == 0 {
        return Err("WAV has 0 channels".to_string());
    }
    let ch = channels as usize;
    let samples: Vec<f32> = match (audio_format, bits_per_sample) {
        (1, 16) => raw
            .chunks_exact(2 * ch)
            .map(|frame| i16::from_le_bytes([frame[0], frame[1]]) as f32 / 32768.0)
            .collect(),
        (1, 24) => raw
            .chunks_exact(3 * ch)
            .map(|frame| {
                let sign = if frame[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                let v = i32::from_le_bytes([frame[0], frame[1], frame[2], sign]);
                v as f32 / 8_388_608.0
            })
            .collect(),
        (3, 32) => raw
            .chunks_exact(4 * ch)
            .map(|frame| f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]))
            .collect(),
        _ => {
            return Err(format!(
                "unsupported WAV format {audio_format} / {bits_per_sample}-bit"
            ))
        }
    };

    if samples.len() < 16 {
        return Err("WAV is too short to form a wavetable".to_string());
    }

    // Extract 5 frames across the file, resampling each to TABLE_SIZE, then
    // forward-FFT each frame to generate band-limited mip levels.
    let frame_len = if samples.len() >= FRAMES * 256 {
        (samples.len() / FRAMES).min(TABLE_SIZE)
    } else {
        samples.len()
    };

    let mut spectra_re = [[0.0f32; TABLE_SIZE]; FRAMES];
    let mut spectra_im = [[0.0f32; TABLE_SIZE]; FRAMES];
    for f in 0..FRAMES {
        let start = if samples.len() > frame_len {
            f * (samples.len() - frame_len) / (FRAMES - 1)
        } else {
            0
        };
        let slice = &samples[start..start + frame_len];
        for (i, dst) in spectra_re[f].iter_mut().enumerate() {
            let x = i as f32 / TABLE_SIZE as f32 * slice.len() as f32;
            let i0 = (x as usize) % slice.len();
            let i1 = (i0 + 1) % slice.len();
            let frac = x - x.floor();
            *dst = slice[i0] + (slice[i1] - slice[i0]) * frac;
        }
        fft_inplace(&mut spectra_re[f], &mut spectra_im[f], false);
    }

    let mut levels = Vec::with_capacity(MIP_LEVELS);
    let mut re = vec![0.0f32; TABLE_SIZE];
    let mut im = vec![0.0f32; TABLE_SIZE];
    for level in 0..MIP_LEVELS {
        let limit = (MAX_HARMONICS >> level).max(1);
        let mut buf = vec![0.0f32; FRAMES * TABLE_SIZE];
        for f in 0..FRAMES {
            re.fill(0.0);
            im.fill(0.0);
            for h in 1..=limit.min(MAX_HARMONICS - 1) {
                re[h] = spectra_re[f][h];
                im[h] = spectra_im[f][h];
                re[TABLE_SIZE - h] = spectra_re[f][TABLE_SIZE - h];
                im[TABLE_SIZE - h] = spectra_im[f][TABLE_SIZE - h];
            }
            fft_inplace(&mut re, &mut im, true);
            let base = f * TABLE_SIZE;
            buf[base..base + TABLE_SIZE].copy_from_slice(&re);
            normalise_cycle(&mut buf[base..base + TABLE_SIZE]);
        }
        levels.push(buf.into_boxed_slice());
    }
    Ok(Table { levels })
}

/// Tiny deterministic PRNG: the bank must be identical for the same firmware on
/// every platform, which rules out anything seeded by time or addresses.
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0xA076_1D64_78BD_642F)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f32(&mut self) -> f32 {
        // 24 bits of mantissa is plenty for harmonic amplitudes.
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }
}

/// Naive DFT magnitude of a single bin, used by the tests to prove the tables
/// carry the harmonics they claim to.
#[cfg(test)]
fn bin_magnitude(cycle: &[f32], harmonic: usize) -> f32 {
    let mut re = 0.0f32;
    let mut im = 0.0f32;
    for (i, &s) in cycle.iter().enumerate() {
        let w = std::f32::consts::TAU * harmonic as f32 * i as f32 / cycle.len() as f32;
        re += s * w.cos();
        im += s * w.sin();
    }
    (re * re + im * im).sqrt() / (cycle.len() as f32 * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_has_expected_shape() {
        let bank = Bank::generate(42);
        assert_eq!(bank.len(), TABLES);
        for t in 0..TABLES {
            for frame in 0..FRAMES {
                assert_eq!(bank.cycle(t, frame).len(), TABLE_SIZE);
            }
        }
    }

    #[test]
    fn tables_are_finite_dc_free_and_normalised() {
        let bank = Bank::generate(7);
        for t in 0..TABLES {
            for frame in 0..FRAMES {
                for level in 0..MIP_LEVELS {
                    let mut peak = 0.0f32;
                    for i in 0..TABLE_SIZE {
                        let s = bank.sample(t, frame as f32, level, i as f32 / TABLE_SIZE as f32);
                        assert!(
                            s.is_finite(),
                            "table {t} frame {frame} level {level} is not finite"
                        );
                        peak = peak.max(s.abs());
                    }
                    assert!(
                        peak <= 1.0,
                        "table {t} frame {frame} level {level} peak {peak}"
                    );
                    assert!(
                        peak > 0.2,
                        "table {t} frame {frame} level {level} is nearly silent"
                    );
                }
            }
        }
    }

    #[test]
    fn factory_tables_carry_the_right_harmonics() {
        let bank = Bank::generate(1);

        // SINE: the centre column is the fundamental only.
        let sine = bank.cycle(0, 2);
        assert!(bin_magnitude(sine, 1) > 0.9);
        assert!(bin_magnitude(sine, 2) < 1e-3);
        assert!(bin_magnitude(sine, 3) < 1e-3);

        // SAW: 1/h across the spectrum.
        let saw = bank.cycle(2, 2);
        let h1 = bin_magnitude(saw, 1);
        for h in [2, 3, 4, 8] {
            let expected = h1 / h as f32;
            assert!(
                (bin_magnitude(saw, h) - expected).abs() < 0.05,
                "saw harmonic {h} deviates"
            );
        }

        // SQUARE: odd harmonics only.
        let square = bank.cycle(3, 2);
        assert!(bin_magnitude(square, 2) < 1e-3);
        assert!(bin_magnitude(square, 4) < 1e-3);
        assert!(bin_magnitude(square, 5) > 0.1);
    }

    #[test]
    fn shape_sweeps_all_five_frames() {
        let bank = Bank::generate(1);
        let phase = 0.25;
        let first = bank.sample(0, 0.0, 0, phase);
        let centre = bank.sample(0, 2.0, 0, phase);
        let last = bank.sample(0, 4.0, 0, phase);
        assert_eq!(bank.sample_shape(0, -1.0, 0, phase), first);
        assert_eq!(bank.sample_shape(0, 0.0, 0, phase), centre);
        assert_eq!(bank.sample_shape(0, 1.0, 0, phase), last);
        // The sine table is pure at the centre and coloured at the edges.
        let expected = 0.99 * (phase * std::f32::consts::TAU).sin();
        assert!((centre - expected).abs() < 0.02);
        assert!((first - centre).abs() > 1e-3);
        assert!((last - centre).abs() > 1e-3);
    }

    #[test]
    fn mip_levels_band_limit_above_nyquist() {
        // 12 kHz at 48 kHz leaves room for 2 harmonics at most; the sampler must
        // pick a level whose harmonic limit respects that.
        let level = Bank::level_for(48_000.0, 12_000.0);
        assert!(level >= 8, "level {level} would alias badly");

        // 20 Hz can use the full table.
        assert_eq!(Bank::level_for(48_000.0, 20.0), 0);

        // Level selection is monotonic in frequency.
        let mut last = 0;
        for f in [20.0, 100.0, 500.0, 2_000.0, 8_000.0, 16_000.0] {
            let l = Bank::level_for(48_000.0, f);
            assert!(l >= last, "level must not decrease with frequency");
            last = l;
        }
    }

    #[test]
    fn user_tables_follow_the_firmware_seed() {
        let a = Bank::generate(0xDEAD_BEEF);
        let b = Bank::generate(0xDEAD_BEEF);
        let c = Bank::generate(0xDEAD_BEE0);
        assert_eq!(a.seed(), b.seed());
        for t in FACTORY_TABLES..TABLES {
            for frame in 0..FRAMES {
                for (x, y) in a.cycle(t, frame).iter().zip(b.cycle(t, frame).iter()) {
                    assert_eq!(x, y, "same seed must produce the same bank");
                }
            }
        }
        // A different digest changes at least one user table.
        let differs = (FACTORY_TABLES..TABLES).any(|t| {
            (0..FRAMES).any(|frame| {
                a.cycle(t, frame)
                    .iter()
                    .zip(c.cycle(t, frame).iter())
                    .any(|(x, y)| x != y)
            })
        });
        assert!(differs, "different seeds must change the user tables");
    }

    #[test]
    fn morph_interpolates_between_frames() {
        let bank = Bank::generate(3);
        let phase = 0.25;
        let a = bank.sample(0, 1.0, 0, phase);
        let b = bank.sample(0, 2.0, 0, phase);
        let mid = bank.sample(0, 1.5, 0, phase);
        assert!(((a + b) * 0.5 - mid).abs() < 1e-6);
        assert_eq!(bank.sample(0, 1.0, 0, phase), a);
    }

    #[test]
    fn user_wav_wavetable_import_works() {
        // Build a minimal valid 16-bit mono WAV containing 5*256 samples.
        let num_samples = 5 * 256usize;
        let data_bytes = (num_samples * 2) as u32;
        let mut wav = Vec::with_capacity(44 + data_bytes as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&96_000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..num_samples {
            let s = (std::f32::consts::TAU * i as f32 / 256.0).sin();
            wav.extend_from_slice(&((s * 30_000.0) as i16).to_le_bytes());
        }

        let bank = Bank::generate(1);
        let updated = bank.with_user_wav(0, &wav).expect("valid wav import");
        assert_eq!(updated.len(), TABLES);
        let cycle = updated.cycle(FACTORY_TABLES, 2);
        assert!(bin_magnitude(cycle, 1) > 0.85);
    }
}
